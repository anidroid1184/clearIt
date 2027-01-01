<p align="center"><img src="recursos/clearit.png" width="96" alt=""></p>
<h1 align="center">clearIt</h1>
<p align="center">Ve en qué se va tu disco, encuentra lo que ya no usas y ponlo en orden. Para Ubuntu, escrito en Rust.</p>

![Mapa del disco](docs/mapa.png)

## Por qué existe

Cuando el disco se llena, lo difícil no es borrar: es saber **qué** sobra sin dañar nada. `tree` y `du` muestran nombres y números; clearIt los convierte en un mapa donde se ve de una vez qué ocupa más y **hace cuánto no lo usas**.

La regla del proyecto es simple: **clearIt recomienda, tú decides.** Nada se marca solo, todo pasa primero por la papelera de Ubuntu y siempre ves la lista completa antes de confirmar.

## Qué hace

### Mapa
Cada bloque es un archivo o carpeta. El tamaño es lo que ocupa de verdad en disco; el color se oscurece mientras más tiempo lleva sin uso. Al lado está el árbol de carpetas, con buscador. Doble clic para entrar y clic derecho para abrir, copiar la ruta o marcar.

### Recomendado
Cachés, dependencias de proyectos quietos (`node_modules`, `target`, entornos de Python), instaladores viejos, comprimidos que ya extrajiste y descargas a medias. Cada grupo dice por qué aparece y si se vuelve a crear solo. Para lo del sistema (apt, registros, snaps viejos) solo muestra la orden: clearIt nunca pide tu contraseña.

![Recomendado](docs/recomendado.png)

### Olvidados
Archivos tuyos que no has abierto ni cambiado en 3 meses, 6 meses, 1 o 2 años. Si una carpeta entera está olvidada, sale una sola vez.

![Olvidados](docs/olvidados.png)

### Duplicados
Compara el contenido completo, no el nombre, y siempre deja al menos la copia más antigua al marcar las sobrantes.

![Duplicados](docs/duplicados.png)

### Ordenar
Reparte los archivos sueltos de una carpeta (por defecto, Descargas) en subcarpetas por tipo y, si quieres, por año. Muestra el plan antes, nunca pisa un archivo y se puede deshacer.

![Ordenar](docs/ordenar.png)

### Papelera
Restaurar o borrar para siempre, que es cuando se libera el espacio.

![Confirmación antes de mover](docs/confirmar.png)

## Instalar

No necesita `sudo`; queda solo para tu usuario.

```sh
curl -fsSL https://raw.githubusercontent.com/anidroid1184/clearIt/main/instalar.sh | sh
```

Después búscalo como **clearIt** entre tus aplicaciones. Para actualizar, repite la misma línea. Para quitarlo:

```sh
curl -fsSL https://raw.githubusercontent.com/anidroid1184/clearIt/main/instalar.sh | sh -s -- quitar
```

### En la terminal

```sh
clearit ~/Videos          # abre la ventana en esa carpeta
clearit --texto           # el análisis como árbol de texto, también por SSH; solo lee
```

## Clonar y compilar

Hace falta [Rust](https://rustup.rs) 1.95 o más reciente y las herramientas básicas de compilación.

```sh
sudo apt install build-essential git
git clone https://github.com/anidroid1184/clearIt
cd clearIt
cargo run --release       # compilar y abrir
cargo test                # pruebas del motor, en carpetas temporales
./empaquetar.sh           # deja el instalable en dist/
```

Para instalar lo que acabas de empaquetar: descomprime `dist/clearit-linux-*.tar.gz` y ejecuta `./instalar.sh` ahí dentro.

## Cómo cuida tus archivos

- **No toca** archivos del sistema, tus carpetas principales (Documentos, Imágenes…), configuración, claves, perfiles de aplicaciones ni el interior de `.git`.
- **Vuelve a revisar** cada elemento justo antes de moverlo. Si cambió desde el análisis, lo deja quieto y te dice por qué.
- **Avisa** si lo que marcaste tiene un proyecto git o si se irían todas las copias de un archivo.
- **No deja huella al leer**: compara duplicados sin alterar la fecha de último acceso.
- **No usa internet** y no envía nada.

### Qué tan confiable es "sin uso"

El último uso es la fecha más reciente entre abrir, modificar y crear el archivo. Ubuntu anota la de abrir con cierta pereza (como mucho una vez al día), suficiente para hablar de meses. Una copia de seguridad o un antivirus también cuentan como abrir. Si el disco está montado con `noatime`, esa fecha no existe y clearIt lo advierte en pantalla.

## Cómo está hecho

| Archivo | Qué contiene |
|---|---|
| `src/escaneo.rs` | Recorrido del disco en paralelo y árbol compacto en memoria |
| `src/reglas.rs` | Recomendaciones y olvidados |
| `src/duplicados.rs` | Comparación por tamaño, comienzo y contenido completo (BLAKE3) |
| `src/limpieza.rs` | Rutas protegidas y papelera: lo único que quita archivos |
| `src/organizar.rs` | Plan de orden, movimiento sin pisar y deshacer |
| `src/mapa.rs` | Reparto de los bloques del mapa |
| `src/ui/` | La ventana, con [egui](https://github.com/emilk/egui) |

## Planes

- Ver el cambio entre un análisis y otro: qué creció esta semana.
- Vista previa de imágenes y PDF antes de decidir.
- Reglas propias para Ordenar, por ejemplo "las facturas van a Documentos/Facturas".
- Seguir trabajando el diseño, sobre todo el movimiento al entrar a una carpeta del mapa.
- Paquete `.deb` y versión en inglés.

## Licencia

[MIT](LICENSE). La letra [Inter](https://github.com/rsms/inter) usa la [OFL](recursos/fuentes/OFL.txt) y los iconos son de [Phosphor](https://phosphoricons.com) (MIT).
