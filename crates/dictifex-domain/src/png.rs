//! Copied from imperifex 377ed9d (crates/imperifex-domain/src/png.rs), unchanged.
//!
//! A PNG file of a picture, without compressing it: for the snapshots that are
//! compared with the design. RGBA with eight bits each, deflate in stored
//! blocks.

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
/// The most a stored block of deflate holds.
const STORED: usize = 65_535;

/// The file of a picture of `width` by `height`, its pixels row by row from the
/// top, four bytes each: red, green, blue and alpha.
pub fn encode(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let row = (width as usize).checked_mul(4);
    let whole = row.and_then(|row| row.checked_mul(height as usize));
    let (Some(row), Some(whole)) = (row.filter(|&row| row > 0), whole) else {
        return Err(format!("no picture of {width} by {height}"));
    };
    if height == 0 || rgba.len() != whole {
        let given = rgba.len();
        return Err(format!("{given} bytes are not {width} by {height} pixels"));
    }
    // Each row starts with its filter: none.
    let mut lines = Vec::with_capacity(whole + height as usize);
    for pixels in rgba.chunks_exact(row) {
        lines.push(0);
        lines.extend_from_slice(pixels);
    }
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    // Eight bits, colour with alpha, and the only compression, filter and no
    // interlacing.
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut file = SIGNATURE.to_vec();
    chunk(&mut file, *b"IHDR", &header)?;
    chunk(&mut file, *b"IDAT", &zlib(&lines))?;
    chunk(&mut file, *b"IEND", &[])?;
    Ok(file)
}

/// A chunk: how long its data is, its kind, the data and the check of both.
fn chunk(into: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) -> Result<(), String> {
    let long = u32::try_from(data.len()).map_err(|_| "the picture is too large")?;
    into.extend_from_slice(&long.to_be_bytes());
    let checked = into.len();
    into.extend_from_slice(&kind);
    into.extend_from_slice(data);
    let check = crc32(&into[checked..]);
    into.extend_from_slice(&check.to_be_bytes());
    Ok(())
}

/// A zlib stream that holds `data` as it is, in stored blocks.
fn zlib(data: &[u8]) -> Vec<u8> {
    let mut stream = vec![0x78, 0x01];
    let mut blocks = data.chunks(STORED).peekable();
    while let Some(block) = blocks.next() {
        stream.push(u8::from(blocks.peek().is_none()));
        // A block is at most `STORED`, which fits.
        let long = block.len() as u16;
        stream.extend_from_slice(&long.to_le_bytes());
        stream.extend_from_slice(&(!long).to_le_bytes());
        stream.extend_from_slice(block);
    }
    stream.extend_from_slice(&adler32(data).to_be_bytes());
    stream
}

/// The check of the chunks of a PNG.
fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (number, entry) in (0u32..).zip(table.iter_mut()) {
        *entry = (0..8).fold(number, |value, _| {
            let carried = if value & 1 == 1 { 0xEDB8_8320 } else { 0 };
            (value >> 1) ^ carried
        });
    }
    !data.iter().fold(!0u32, |check, &byte| {
        table[((check ^ u32::from(byte)) & 0xff) as usize] ^ (check >> 8)
    })
}

/// The check of a zlib stream.
fn adler32(data: &[u8]) -> u32 {
    const MODULUS: u32 = 65_521;
    let (low, high) = data.iter().fold((1u32, 0u32), |(low, high), &byte| {
        let low = (low + u32::from(byte)) % MODULUS;
        (low, (high + low) % MODULUS)
    });
    (high << 16) | low
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checks_give_the_known_values() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
        assert_eq!(adler32(b""), 1);
    }

    #[test]
    fn a_picture_of_one_pixel_is_the_whole_file_expected() {
        let file = encode(1, 1, &[10, 20, 30, 255]).unwrap();
        assert_eq!(file[..8], SIGNATURE);
        // The header: thirteen bytes, one by one, eight bits of RGBA.
        assert_eq!(file[8..16], [0, 0, 0, 13, b'I', b'H', b'D', b'R']);
        assert_eq!(file[16..29], [0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0]);
        // The data: the zlib header, one last stored block of the filter and
        // the pixel, and its check.
        let data = [0x78, 0x01, 1, 5, 0, 0xfa, 0xff, 0, 10, 20, 30, 255];
        assert_eq!(file[41..53], data);
        assert_eq!(file[53..57], adler32(&[0, 10, 20, 30, 255]).to_be_bytes());
        let end = [0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82];
        assert_eq!(file[file.len() - 12..], end);
    }

    #[test]
    fn more_than_a_block_holds_is_split_and_only_the_last_one_ends() {
        let stream = zlib(&vec![7; STORED + 1]);
        assert_eq!(stream[2..7], [0, 0xff, 0xff, 0, 0]);
        let second = 7 + STORED;
        assert_eq!(stream[second..second + 6], [1, 1, 0, 0xfe, 0xff, 7]);
        assert_eq!(stream.len(), second + 6 + 4);
    }

    #[test]
    fn bytes_that_are_not_the_picture_said_give_an_error() {
        assert!(encode(2, 1, &[0; 4]).is_err());
        assert!(encode(0, 1, &[]).is_err());
        assert!(encode(1, 0, &[]).is_err());
    }
}
