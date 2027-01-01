mod ui;

const AYUDA: &str = "clearIt: ve en qué se va tu disco y libera espacio sin sorpresas.

Uso:
  clearit [carpeta]           abre la ventana (por defecto, tu carpeta personal)
  clearit --texto [carpeta]   muestra el análisis en la terminal; solo lee
  clearit --version";

fn main() -> std::process::ExitCode {
    let mut texto = false;
    let mut carpeta = None;
    for a in std::env::args_os().skip(1) {
        match a.to_str() {
            Some("--texto" | "-t") => texto = true,
            Some("--ayuda" | "--help" | "-h") => {
                println!("{AYUDA}");
                return 0.into();
            }
            Some("--version" | "-V") => {
                println!("clearit {}", env!("CARGO_PKG_VERSION"));
                return 0.into();
            }
            Some(o) if o.starts_with('-') => {
                eprintln!("No conozco la opción {o}.\n\n{AYUDA}");
                return 2.into();
            }
            _ => carpeta = Some(std::path::PathBuf::from(a)),
        }
    }
    let carpeta = carpeta.unwrap_or_else(clearit::util::home);
    let r = if texto {
        clearit::texto::informe(&carpeta).map_err(|e| format!("No pude leer {}: {e}", carpeta.display())).map(|s| {
            use std::io::Write;
            let _ = std::io::stdout().write_all(s.as_bytes());
        })
    } else {
        ui::abrir(carpeta).map_err(|e| format!("No pude abrir la ventana: {e}\nPrueba con: clearit --texto"))
    };
    match r {
        Ok(()) => 0.into(),
        Err(e) => {
            eprintln!("{e}");
            1.into()
        }
    }
}
