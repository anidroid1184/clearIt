use clearit::escaneo::{Arbol, Progreso, escanear};
use clearit::{duplicados, limpieza, mapa, organizar, reglas, util};
use std::fs::{self, File, FileTimes};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const MB: usize = 1_000_000;

fn crear(p: &Path, bytes: usize) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    let semilla = p.to_string_lossy().bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    fs::write(p, (0..bytes).map(|i| (i as u32 ^ semilla) as u8).collect::<Vec<_>>()).unwrap();
}
/// btime no se puede falsificar, así que las pruebas adelantan el reloj del árbol en su lugar.
fn casa() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let h = t.path().canonicalize().unwrap().join("ana");
    fs::create_dir_all(h.join("Descargas")).unwrap();
    (t, h)
}
fn ver(h: &Path) -> Arbol {
    escanear(h, &Progreso::default()).unwrap()
}
fn envejecer(a: &mut Arbol, h: &Path, rutas: &[&str]) {
    let viejo = a.cuando - 800 * util::DIA;
    for r in rutas {
        let raiz = a.buscar_ruta(&h.join(r)).unwrap();
        let mut ids = vec![];
        a.recorrer(raiz, &mut |i| {
            ids.push(i);
            true
        });
        ids.iter().for_each(|i| a.nodos[*i as usize].usado = viejo);
    }
}

#[test]
fn suma_bloques_y_cuenta_una_vez_los_enlaces_duros() {
    let (_t, h) = casa();
    crear(&h.join("a/uno.bin"), 3 * MB);
    fs::hard_link(h.join("a/uno.bin"), h.join("a/otro.bin")).unwrap();
    std::os::unix::fs::symlink("/usr", h.join("a/enlace")).unwrap();
    let a = ver(&h);
    let du = fs::metadata(h.join("a/uno.bin")).unwrap().blocks() * 512;
    assert!(a.n(0).disco >= du && a.n(0).disco < du + 100_000, "{}", a.n(0).disco);
    assert_eq!(a.n(0).archivos, 3);
    for i in 1..a.nodos.len() as u32 {
        assert_eq!(a.buscar_ruta(&a.ruta(i)), Some(i));
    }
}

#[test]
fn olvidados_agrupa_carpetas_y_respeta_lo_ajeno() {
    let (_t, h) = casa();
    for r in ["Descargas/viejo.mkv", "Viaje/a.jpg", "Viaje/b.jpg", "Mixta/v.iso", "Mixta/n.iso", ".config/app/x.db", "web/asset.bin"] {
        crear(&h.join(r), 2 * MB);
    }
    crear(&h.join("web/package.json"), 10);
    let mut a = ver(&h);
    envejecer(&mut a, &h, &["Descargas", "Viaje", "Mixta/v.iso", ".config", "web/asset.bin"]);
    let mut v: Vec<_> = reglas::olvidados(&a, &h, a.cuando - 365 * util::DIA, MB as u64).iter().map(|i| a.ruta(*i)).collect();
    v.sort();
    // Descargas es carpeta principal: sale su archivo, no ella. Ni .config ni el proyecto en uso aparecen.
    assert_eq!(v, [h.join("Descargas/viejo.mkv"), h.join("Mixta/v.iso"), h.join("Viaje")]);
}

#[test]
fn al_mirar_todo_el_disco_solo_salen_archivos_personales() {
    let (_t, h) = casa();
    let raiz = h.parent().unwrap().to_path_buf();
    for r in ["usr/lib/libgrande.so", "usr/lib/copia.so", "ana/snap/app/1/datos", "ana/viejo.iso", "srv/p/__pycache__/x.pyc"] {
        crear(&raiz.join(r), 2 * MB);
    }
    fs::copy(raiz.join("usr/lib/libgrande.so"), raiz.join("usr/lib/copia.so")).unwrap();
    let mut a = ver(&raiz);
    envejecer(&mut a, &raiz, &["usr", "ana", "srv"]);
    let v: Vec<_> = reglas::olvidados(&a, &h, a.cuando - util::DIA, 1).iter().map(|i| a.ruta(*i)).collect();
    assert_eq!(v, [h.join("viejo.iso")]);
    assert!(reglas::recomendar(&a, &h).is_empty());
    assert!(duplicados::buscar(&a, &h, 1, &Default::default()).is_empty());
}

#[test]
fn recomienda_solo_lo_que_reconoce() {
    let (_t, h) = casa();
    for r in [
        ".cache/navegador/x", "quieto/node_modules/lib/x", "activo/node_modules/lib/x", "suelta/node_modules/x",
        "Descargas/app.deb", "Descargas/fotos.zip", "Descargas/fotos/1.jpg", "Descargas/solo.zip", ".vscode/extensions/e/node_modules/x",
    ] {
        crear(&h.join(r), 6 * MB);
    }
    for p in ["quieto", "activo", ".vscode/extensions/e"] {
        crear(&h.join(p).join("package.json"), 10);
    }
    let mut a = ver(&h);
    envejecer(&mut a, &h, &["quieto", "suelta", "Descargas/app.deb"]);
    let todo: Vec<_> = reglas::recomendar(&a, &h).iter().flat_map(|g| g.items.iter().map(|i| a.ruta(*i))).collect();
    let espero = [".cache/navegador", "quieto/node_modules", "Descargas/app.deb", "Descargas/fotos.zip"].map(|r| h.join(r));
    assert_eq!(todo, espero);
    assert!(todo.iter().all(|r| limpieza::permitido(r, &h).is_ok()));
}

#[test]
fn rutas_protegidas() {
    let h = Path::new("/home/ana");
    for r in [
        "/", "/home", "/home/ana", "/home/otra/x", "/etc/fstab", "/usr/bin/ls", "/home/ana/Descargas", "/home/ana/Documentos",
        "/home/ana/.ssh/id", "/home/ana/.config", "/home/ana/.cache", "/home/ana/.cargo/bin", "/home/ana/snap/firefox",
        "/home/ana/p/.git/objects", "/home/ana/Viaje/../.ssh", "/media/ana/USB", "/mnt/datos", "rel/ativa",
    ] {
        assert!(limpieza::permitido(Path::new(r), h).is_err(), "{r}");
    }
    for r in ["/home/ana/Descargas/x.iso", "/home/ana/Viaje", "/home/ana/.cache/mozilla", "/media/ana/USB/x", "/home/ana/snap/firefox/common/.cache"] {
        assert!(limpieza::permitido(Path::new(r), h).is_ok(), "{r}");
    }
}

#[test]
fn duplicados_exactos_sin_tocar_la_fecha_de_acceso() {
    let (_t, h) = casa();
    crear(&h.join("a.bin"), 2 * MB);
    fs::copy(h.join("a.bin"), h.join("b.bin")).unwrap();
    fs::hard_link(h.join("a.bin"), h.join("c.bin")).unwrap();
    // Mismo tamaño y mismo comienzo, pero distinto al final.
    let mut casi = fs::read(h.join("a.bin")).unwrap();
    *casi.last_mut().unwrap() ^= 1;
    fs::write(h.join("casi.bin"), casi).unwrap();
    let viejo = SystemTime::now() - Duration::from_secs(900 * 86_400);
    for f in ["a.bin", "b.bin", "casi.bin"] {
        File::options().write(true).open(h.join(f)).unwrap().set_times(FileTimes::new().set_accessed(viejo).set_modified(viejo)).unwrap();
    }
    let antes = fs::metadata(h.join("b.bin")).unwrap().atime();
    let a = ver(&h);
    let g = duplicados::buscar(&a, &h, 1, &Default::default());
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].len(), 2);
    assert_eq!(fs::metadata(h.join("b.bin")).unwrap().atime(), antes);
}

#[test]
fn ordenar_no_pisa_nada_y_se_deshace() {
    let (_t, h) = casa();
    let d = h.join("Descargas");
    for f in ["tesis.pdf", "foto.JPG", "raro.xyz", ".oculto", "bajando.crdownload", "Documentos/tesis.pdf", "proyecto/main.rs"] {
        crear(&d.join(f), 50);
    }
    let original = fs::read(d.join("Documentos/tesis.pdf")).unwrap();
    let plan = organizar::proponer(&d, false).unwrap();
    assert_eq!(plan.len(), 3);
    let (hechos, fallos) = organizar::aplicar(&plan);
    assert_eq!((hechos.len(), fallos), (3, 0));
    assert!(d.join("Documentos/tesis (2).pdf").exists() && d.join("Imágenes/foto.JPG").exists());
    assert_eq!(fs::read(d.join("Documentos/tesis.pdf")).unwrap(), original);
    assert!(organizar::admite(&d, &h).is_ok());
    for no in ["/etc", "/usr/share"].map(PathBuf::from).into_iter().chain([h.join(".config")]) {
        assert!(organizar::admite(&no, &h).is_err());
    }
    crear(&h.join("repo/Cargo.toml"), 5);
    assert!(organizar::admite(&h.join("repo/src"), &h).is_err());
    organizar::guardar_diario(&h, &hechos).unwrap();
    assert!(organizar::deshacer(&organizar::leer_diario(&h)).is_empty());
    assert!(d.join("tesis.pdf").exists() && d.join("foto.JPG").exists());
    assert!(!d.join("Imágenes").exists() && d.join("Documentos/tesis.pdf").exists());
}

// Una sola prueba usa la papelera real, porque depende de la variable XDG_DATA_HOME del proceso.
#[test]
fn papelera_ida_y_vuelta() {
    let (_t, h) = casa();
    unsafe { std::env::set_var("XDG_DATA_HOME", h.join(".local/share")) };
    crear(&h.join("Viaje/a.jpg"), MB);
    crear(&h.join("cambia.bin"), MB);
    crear(&h.join("intacto.bin"), MB);
    std::os::unix::fs::symlink(h.join("intacto.bin"), h.join("enlace")).unwrap();
    let mut a = ver(&h);
    let id = |a: &Arbol, r: &str| a.buscar_ruta(&h.join(r)).unwrap();
    let (carpeta, foto, cambia, enlace) = (id(&a, "Viaje"), id(&a, "Viaje/a.jpg"), id(&a, "cambia.bin"), id(&a, "enlace"));
    assert_eq!(limpieza::sin_repetir(&a, [carpeta, foto]), [carpeta]);

    crear(&h.join("cambia.bin"), 10);
    assert!(matches!(limpieza::a_la_papelera(&limpieza::pieza(&a, cambia), &h), limpieza::Resultado::Omitido(_)));
    assert!(h.join("cambia.bin").exists());

    let antes = a.n(0).disco;
    for i in [carpeta, enlace] {
        assert_eq!(limpieza::a_la_papelera(&limpieza::pieza(&a, i), &h), limpieza::Resultado::Movido);
        a.quitar(i);
    }
    assert!(!h.join("Viaje").exists() && a.n(0).disco < antes);
    assert!(h.join("intacto.bin").exists(), "mover un enlace no toca el archivo al que apunta");

    let p = limpieza::papelera();
    assert_eq!(p.len(), 2);
    let viaje = p.iter().find(|e| e.item.name == "Viaje").unwrap();
    assert!(viaje.bytes >= MB as u64);
    limpieza::restaurar(vec![viaje.item.clone()]).unwrap();
    assert!(h.join("Viaje/a.jpg").exists());
    limpieza::borrar_para_siempre(limpieza::papelera().into_iter().map(|e| e.item).collect()).unwrap();
    assert!(limpieza::papelera().is_empty() && h.join("intacto.bin").exists());
}

#[test]
fn mapa_reparte_toda_el_area() {
    let r = mapa::Caja { x: 0.0, y: 0.0, w: 600.0, h: 400.0 };
    let pesos = [600, 600, 400, 300, 200, 200, 100];
    let c = mapa::repartir(&pesos, r, 1.0);
    assert_eq!(c.len(), pesos.len());
    for (c, p) in c.iter().zip(pesos) {
        assert!((c.w * c.h - p as f32 * 100.0).abs() < 2.0);
        assert!(c.x >= -0.01 && c.y >= -0.01 && c.x + c.w <= 600.1 && c.y + c.h <= 400.1);
    }
}

#[test]
fn textos() {
    assert_eq!(util::tam(1_500_000_000), "1,5 GB");
    assert_eq!(util::tam(999_999), "1,0 MB");
    assert_eq!(util::hace(0, 364 * util::DIA), "hace 11 meses");
    assert_eq!(util::hace(0, 365 * util::DIA), "hace 1 año");
}
