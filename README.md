<p align="center"><img src="recursos/clearit.png" width="96" alt=""></p>
<h1 align="center">clearIt</h1>
<p align="center">See where your disk space goes, find what you no longer use and put it in order. For Ubuntu, written in Rust.</p>

![Disk map](docs/mapa.png)

## Why it exists

When a disk fills up, the hard part is not deleting: it is knowing **what** you can spare without breaking anything. `tree` and `du` show names and numbers; clearIt turns them into a map where you see at a glance what takes the most space and **how long ago you last used it**.

The rule of the project is simple: **clearIt recommends, you decide.** Nothing is selected on its own, everything goes through the Ubuntu trash first, and you always see the full list before you confirm.

## What it does

The interface is in Spanish for now, so each section below also gives the name you will see on screen.

### Map (Mapa)
Each block is a file or a folder. Its size is the space it really takes on disk; its color gets darker the longer it has gone unused. Next to it is the folder tree, with search. Double-click to go in, and right-click to open, copy the path or select.

### Recommended (Recomendado)
Caches, dependencies of idle projects (`node_modules`, `target`, Python environments), old installers, archives you already extracted and unfinished downloads. Each group says why it is there and whether it will be created again on its own. For system items (apt, logs, old snaps) it only shows the command: clearIt never asks for your password.

![Recommended](docs/recomendado.png)

### Forgotten (Olvidados)
Your own files that you have not opened or changed in 3 months, 6 months, 1 year or 2 years. If a whole folder is forgotten, it is listed only once.

![Forgotten](docs/olvidados.png)

### Duplicates (Duplicados)
Compares the full content, not the name, and always keeps at least the oldest copy when it selects the extra ones.

![Duplicates](docs/duplicados.png)

### Tidy up (Ordenar)
Sorts the loose files of a folder (Downloads by default) into subfolders by type and, if you want, by year. It shows the plan first, never overwrites a file, and can be undone.

![Tidy up](docs/ordenar.png)

### Trash (Papelera)
Restore, or delete for good, which is when the space is freed.

![Confirmation before moving](docs/confirmar.png)

## Install

It does not need `sudo`; it is installed only for your user.

```sh
curl -fsSL https://raw.githubusercontent.com/anidroid1184/clearIt/main/instalar.sh | sh
```

Then look for **clearIt** among your applications. To update, run the same line again. To remove it:

```sh
curl -fsSL https://raw.githubusercontent.com/anidroid1184/clearIt/main/instalar.sh | sh -s -- quitar
```

### In the terminal

```sh
clearit ~/Videos          # opens the window in that folder
clearit --texto           # the analysis as a text tree, also over SSH; read-only
```

## Clone and build

You need [Rust](https://rustup.rs) 1.95 or later and the basic build tools.

```sh
sudo apt install build-essential git
git clone https://github.com/anidroid1184/clearIt
cd clearIt
cargo run --release       # build and open
cargo test                # engine tests, in temporary folders
./empaquetar.sh           # leaves the installable package in dist/
```

To install what you just packaged, extract `dist/clearit-linux-*.tar.gz` and run `./instalar.sh` inside it.

## How it takes care of your files

- **It does not touch** system files, your main folders (Documents, Pictures…), settings, keys, application profiles or the inside of `.git`.
- **It checks again** each item right before moving it. If it changed since the analysis, clearIt leaves it alone and tells you why.
- **It warns you** if your selection contains a git project or if every copy of a file would go.
- **It leaves no trace when reading**: it compares duplicates without changing the last access date.
- **It does not use the internet** and sends nothing.

### How reliable is "unused"

The last use is the most recent date among opening, modifying and creating the file. Ubuntu records the opening date somewhat lazily (at most once a day), which is enough to talk about months. A backup or an antivirus also counts as opening. If the disk is mounted with `noatime`, that date does not exist and clearIt says so on screen.

## How it is made

| File | What it contains |
|---|---|
| `src/escaneo.rs` | Parallel disk scan and a compact tree in memory |
| `src/reglas.rs` | Recommendations and forgotten files |
| `src/duplicados.rs` | Comparison by size, beginning and full content (BLAKE3) |
| `src/limpieza.rs` | Protected paths and trash: the only part that removes files |
| `src/organizar.rs` | Tidy-up plan, moving without overwriting, and undo |
| `src/mapa.rs` | Layout of the map blocks |
| `src/ui/` | The window, with [egui](https://github.com/emilk/egui) |

## Contributing and security

Every change goes through a pull request with automatic checks: commit messages, versions, secrets, vulnerable packages and code analysis. [CONTRIBUTING.md](CONTRIBUTING.md) explains the rules and [SECURITY.md](SECURITY.md) how to report a vulnerability.

## Roadmap

- See what changed between two analyses: what grew this week.
- Preview images and PDFs before deciding.
- Your own rules for tidying up, for example "invoices go to Documents/Invoices".
- Keep working on the design, especially the motion when you enter a folder of the map.
- A `.deb` package and an English version of the app.

## License

[MIT](LICENSE). The [Inter](https://github.com/rsms/inter) typeface uses the [OFL](recursos/fuentes/OFL.txt) and the icons are from [Phosphor](https://phosphoricons.com) (MIT).
