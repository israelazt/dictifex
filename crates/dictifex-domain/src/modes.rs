//! The states of the interface that the domain knows about.

/// The modes of the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Grabar,
    Editar,
    Ajustes,
}

/// What is heard and drawn in the edit mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Listen {
    Original,
    #[default]
    Limpio,
}
