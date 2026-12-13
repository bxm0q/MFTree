<p align="center">
  <img src="assets/logo.svg" width="80" height="80" alt="">
</p>

<h1 align="center">MFTree</h1>

<p align="center">
  NTFS disk space analyzer for Windows 10 and 11 · x64
</p>

<p align="center">
  <strong>English</strong> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.uk.md">Українська</a>
</p>

<p align="center">
  <a href="https://github.com/bxm0q/MFTree/releases">Downloads</a> ·
  <a href="docs/development.md">Build guide</a> ·
  <a href="docs/algorithms.md">Algorithms</a> ·
  <a href="docs/limitations.md">Limitations</a> ·
  <a href="LICENSE">MIT</a>
</p>

MFTree shows which files and folders take up the most space. It reads the NTFS Master File Table (MFT) once per scan. You can then explore the treemap and filter the results without scanning the drive again.

[![Disk analysis in dark mode with a nested treemap and a breakdown by file extension](docs/screenshots/analysis.jpg)](docs/screenshots/analysis.jpg)

| Large files | Duplicates |
| :--- | :--- |
| [![Light mode showing archives of at least 100 MiB and the file actions menu](docs/screenshots/large-files.jpg)](docs/screenshots/large-files.jpg) | [![Dark mode showing two of three identical files selected](docs/screenshots/duplicates.jpg)](docs/screenshots/duplicates.jpg) |
| Filtering by size and category finds 18 archives of at least 100 MiB. | With two copies selected, MFTree disables the checkbox for the last copy. |

*These screenshots show the MFTree Demo folder with the interface set to Ukrainian. Click any screenshot to enlarge it.*

## Getting started

1. Download the x64 installer from [Releases](https://github.com/bxm0q/MFTree/releases) or [build from source](#build-from-source).
2. Run MFTree as a standard user. The interface defaults to Russian. To switch to English, go to **Настройки → Язык → English**. Ukrainian and Polish are also available.
3. In **Overview**, select **Scan MFT** or **Choose folder**. Windows will ask for permission to read the metadata. Only the separate MFT reader runs with elevated privileges.

> Even when you select a single folder, MFTree reads metadata for the entire volume, including names in restricted folders. If you decline the Windows prompt, the scan stops. FAT32 and exFAT drives appear in Overview but cannot be scanned.

## Reading the treemap

Each rectangle represents a file or folder. Its area reflects its logical size. File colors correspond to extensions. Select an extension in the table on the right to highlight matching files.

| Action | Result |
| --- | --- |
| Hover over a rectangle | See the name, size, type and full path |
| Double-click a folder | Zoom in on its contents |
| Double-click a file | Jump to its row in the table |
| Select **All files** | See a separate tile for every file, including empty files |

The sum of file sizes can differ from the space used on disk. Hard links, compression and sparse files all affect the comparison.

## Finding files and freeing up space

- **Large files** — Set a minimum size, select a category or filter by extension. Sort the results or show a file in File Explorer.
- **Duplicates** — MFTree groups files by size, accounts for hard links and compares BLAKE3 hashes. Before deleting a file, it compares the contents byte for byte with a copy you keep.
- **Cleanup** — Review temporary files, crash dumps or a folder of your choice. You select files manually. If Windows cannot move a file to the Recycle Bin, MFTree leaves it in place. Permanent deletion requires separate confirmation.

MFTree runs locally. SQLite stores settings and operation summaries. The file tree and hashes stay in memory.

## Build from source

You need 64-bit Windows, WebView2, Node.js 26, stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK. See the [setup and testing guide](docs/development.md) in Ukrainian.

```powershell
git clone https://github.com/bxm0q/MFTree.git
cd MFTree
npm.cmd ci
npm.cmd run tauri dev
```

Run `npm.cmd run tauri build` to create the installer in `src-tauri/target/release/bundle/nsis/`.

## Documentation

The following guides are in Ukrainian.

- [Architecture and communication between Rust and React](docs/architecture.md)
- [MFT parsing, treemap layout and duplicate detection](docs/algorithms.md)
- [Tests and performance measurements](docs/testing.md)
- [Limitations and file handling](docs/limitations.md)
- [Contributing](CONTRIBUTING.md)

MFTree is available under the [MIT License](LICENSE).
