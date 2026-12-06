//! The rule that recovers a take whose recording was cut short (D5).

/// Bytes of the header of a plain WAV file.
pub const HEADER_LEN: u64 = 44;
/// Bytes of one frame of mono 24-bit audio.
pub const BLOCK_ALIGN_24_MONO: u64 = 3;

/// The two sizes a WAV header must say for a file of `len` bytes: `(riff_size, data_size)`.
/// A sample cut in half at the end is left out.
pub fn sizes_from_len(len: u64, header_len: u64, block_align: u64) -> (u64, u64) {
    let block = block_align.max(1);
    let data = len.saturating_sub(header_len) / block * block;
    (header_len - 8 + data, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_number_of_samples_is_kept() {
        let (riff, data) = sizes_from_len(44 + 3000, HEADER_LEN, BLOCK_ALIGN_24_MONO);
        assert_eq!((riff, data), (36 + 3000, 3000));
    }

    #[test]
    fn a_sample_cut_in_half_is_dropped() {
        let (riff, data) = sizes_from_len(44 + 3000 + 2, HEADER_LEN, BLOCK_ALIGN_24_MONO);
        assert_eq!((riff, data), (36 + 3000, 3000));
    }

    #[test]
    fn a_file_with_only_a_header_has_no_data() {
        assert_eq!(sizes_from_len(44, HEADER_LEN, BLOCK_ALIGN_24_MONO), (36, 0));
        assert_eq!(sizes_from_len(10, HEADER_LEN, BLOCK_ALIGN_24_MONO), (36, 0));
    }
}
