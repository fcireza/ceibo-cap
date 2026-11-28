//! Lista de ventanas grabables. Por ahora es un esqueleto: todas las
//! implementaciones devuelven una lista vacía hasta poder probarlas en máquinas reales.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowEntry {
    /// Linux: id X11 (por ejemplo `0x1a00003`). Windows: título de la ventana.
    pub id: String,
    /// Texto que se muestra en el menú.
    pub title: String,
}

pub trait WindowLister: Send + Sync {
    fn list(&self) -> Vec<WindowEntry>;
}

/// TODO(T12): listar ventanas X11 (por ejemplo con `_NET_CLIENT_LIST`) y probar en Linux real.
pub struct X11WindowLister;

impl WindowLister for X11WindowLister {
    fn list(&self) -> Vec<WindowEntry> {
        Vec::new()
    }
}

/// TODO(T12): enumerar ventanas visibles de Windows (`EnumWindows`) y probar en Windows real.
pub struct WindowsWindowLister;

impl WindowLister for WindowsWindowLister {
    fn list(&self) -> Vec<WindowEntry> {
        Vec::new()
    }
}

/// Sin implementación (otros sistemas, por ejemplo macOS al desarrollar).
pub struct EmptyWindowLister;

impl WindowLister for EmptyWindowLister {
    fn list(&self) -> Vec<WindowEntry> {
        Vec::new()
    }
}

pub fn default_lister() -> Box<dyn WindowLister> {
    if cfg!(target_os = "linux") {
        Box::new(X11WindowLister)
    } else if cfg!(target_os = "windows") {
        Box::new(WindowsWindowLister)
    } else {
        Box::new(EmptyWindowLister)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stub_listers_return_empty_lists() {
        assert!(X11WindowLister.list().is_empty());
        assert!(WindowsWindowLister.list().is_empty());
        assert!(EmptyWindowLister.list().is_empty());
        assert!(default_lister().list().is_empty());
    }
}
