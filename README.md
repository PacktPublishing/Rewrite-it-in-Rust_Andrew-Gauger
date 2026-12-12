# Rewrite It in Rust

This is the code repository for *Rewrite It in Rust*, by Andrew Gauger, published by Packt.

The book follows one fictional company, Cairn Systems, through three rewrites of three legacy systems. Part I moves the math behind a fleet-tracking map out of JavaScript and into a Rust core compiled to WebAssembly. Part II retires a ten-year-old Microsoft Access database, from recovering its business rules through the cutover to a Rust desktop app on PostgreSQL. Part III replaces the C firmware on Cairn's field sensors with Rust.

Every benchmark, test result, and compiler error printed in the book came from the code in this repository. Where a folder holds captured output (`*-output.txt`, `outputs/`, `bench-output.json`), it is the verbatim output of the run the chapter quotes.

## Chapters

| Chapter | Title | Code |
|---|---|---|
| 1 | Inventory Legacy Systems | [No code](chapter1/) |
| 2 | Choosing a Strategy, Finding the Bottleneck | [chapter2](chapter2/): the four-language interpreter-lock benchmark, plus an [ARM-optimized Rust build](chapter2/gil-demo/README.md#arm-optimization) |
| 3 | Mounting a Rust Core Compiled to WebAssembly | [chapter3](chapter3/): the Rails site before and after `viz-core`, plus the browser benchmark |
| 4 | From Bounding Box to Density Grid | [chapter4](chapter4/): Web Mercator projection and kernel density estimation in `viz-core` |
| 5 | Painting the Heatmap Onto a Moving Map | [chapter5](chapter5/): painting the canvas from Rust with `web-sys`, plus the paint benchmark |
| 6 | The File Nobody Could Touch | [chapter6](chapter6/): the naive "just export it" run against PostgreSQL |
| 7 | Reading the Ruins | [chapter7](chapter7/): rule inventory, interview data, and the AI test-drafting harness |
| 8 | Modeling the Rules in Rust | [chapter8](chapter8/): the `cairn-core` crate as of this chapter, in [`chapter8/crate`](chapter8/crate/) |
| 9 | Building the Replacement: Strategy, Identity, and Schema | [chapter9](chapter9/): the workspace as of this chapter, with the `migration` and `cairn-auth` crates, in [`chapter9/crate`](chapter9/crate/), and the test Entra tenant |
| 10 | Making It Feel Like the Datasheet | [chapter10](chapter10/): the workspace as of this chapter, with the form kit (`cairn-forms`, `cairn-forms-derive`) and the desktop app (`cairn-app`), in [`chapter10/crate`](chapter10/crate/) |
| 11 | Talking to Postgres Without Freezing the UI | [chapter11](chapter11/): the background worker, the orchestrator, saves to Postgres, and `mock-manufacturer`, a stand-in for the manufacturer's ordering API |
| 12 | Concurrency Without Locking | [chapter12](chapter12/): a version check on every save, the three-way conflict dialog, and list rows that show a save before Postgres answers |
| 13 | The Order Form as a State Machine | [chapter13](chapter13/): the order form's save lifecycle as one value, the product search, and two measured alternatives to it, a prefix index and a trigram index |
| 14 | Printing an Invoice Without Drawing It | [chapter14](chapter14/): the reports, through `handlebars` templates and WeasyPrint, plus V1's report VBA |
| 15 | Extraction and Cutover | [chapter15](chapter15/): `cairn-etl`, which loads V1's Access file into Postgres, shadow mode, the month-end comparison, and the manufacturer reconciliation |
| 16 | A Kernel That Catches Its Own Bugs | [chapter16](chapter16/): V1, the deployed C firmware, and `cairn-kernel`, which runs V1's modules behind MPU fences; `cairn-gateway`, which sends the update that bricks V1, and the captures of it faulting under the kernel instead |

## Battery packs

[`riir-battery-pack/`](riir-battery-pack/) holds one [battery pack](https://battery-pack-rs.github.io/battery-pack/) per Part: the crates each Part depends on, with a starter template. Install the tool with `cargo install cargo-bp`, then, from this repository's root, start a Part II app with:

```sh
cargo bp new riir-gui --path riir-battery-pack/part2-gui --template gui-core --name my-back-office
```

## The Part II database

Chapters 6 to 15 all work against the same Access database, kept once in [`part 2/`](part%202/) at the root of this repository. Scripts in those chapters find it by relative path, so keep the folder name as it is, space included.

- `CairnSystems1.accdb`: the working database with sample data.
- `CairnSystems_History.accdb`: the same database filled with ten years of fictional history. This is the copy the chapters measure.
- `CairnBuild.bas`, `CairnForms.bas`, `CairnReports.bas`, `CairnHistory.bas`: the VBA that generates both databases from nothing.
- `MockManufacturer/`: a stand-in for the manufacturer's order API.
- `MonthEnd/`: `Export-MonthEnd.ps1`, which writes V1's month-end lists out of Access for Chapter 15's comparison.
- `ScreenshotHarness/`: the PowerShell that screenshots V1 for the book's figures.
- `crate/`: the finished Cairn V2 workspace, as it stands after Chapter 15. Each chapter folder from 8 on holds its own copy as that chapter printed it. Its README maps each crate to its chapter and lists the run commands.

Everyone in the database, and the company itself, is fictional. The sample passwords in `part 2/README.md` are deliberately weak, because Chapter 8 deletes that table.

## The Part III hardware

[`part 3/`](part%203/) holds the hardware Chapters 16 to 21 run on: the bench (a NUCLEO-F446RE development board, two sensor breakouts, and a USB serial adapter), its wiring figures, and the production board Cairn would manufacture, as a KiCad project with its bill of materials. [`part 3/README.md`](part%203/README.md) describes the folder.

## Software and hardware

| Chapters | Software | Notes |
|---|---|---|
| 2 to 8 | Rust 1.95 or later (`rustup`, `cargo`) | Captured output was produced with rustc 1.99.0 |
| 3 to 5 | `wasm-pack`, the `wasm32-unknown-unknown` target | `rustup target add wasm32-unknown-unknown` |
| 3 to 5 | Ruby 3.4.1, Rails 8.0 | For the Cairn Systems website |
| 3, 5 | Node.js and Playwright | For the browser benchmarks |
| 2 | Python 3.14, Ruby 3.4, Node.js 23 | For the interpreter-lock comparison |
| 6 to 8, 15 | `mdbtools` (`mdb-export`; 1.0.1 for Chapter 15) | Reads the Access database on macOS and Linux |
| 6, 9 to 15 | PostgreSQL 17 (17.11 for Chapter 9) | `initdb`, `pg_ctl`, and `psql` on your `PATH` |
| 6 to 8 | Microsoft Access 2010 or later on Windows | Only to open the database interactively |
| 7 | Python 3, plus an Apple Silicon Mac for a local model run | Only to re-run the AI harness itself |
| 9 | Azure CLI (`az`) 2.91 or later | `brew install azure-cli`. Only to set up the test Entra tenant; see [`chapter9/cairn-auth`](chapter9/cairn-auth/) |
| 10 | `cargo-expand` | `cargo install cargo-expand`. Only to reproduce the derive's expansion |
| 11 to 15 | `sqlx-cli` 0.9.0 | `cargo install sqlx-cli --version 0.9.0`. Only after changing a query: without `DATABASE_URL` the build reads the `.sqlx/` cache |
| 14, 15 | WeasyPrint (70.0 here) | `brew install weasyprint`. Turns the report HTML into PDFs |
| 14 | poppler (`pdfinfo`, `pdftotext`) | The report tests read the PDFs back |
| 15 | Microsoft Access on Windows | Only to re-export V1's month-end lists (`part 2/MonthEnd/`) |
| 16 | Arm GNU Toolchain (14.2.rel1 here) | Builds V1, and supplies newlib to the kernel |
| 16 | `probe-rs` (0.32.0 here), the `thumbv7em-none-eabihf` target | `rustup target add thumbv7em-none-eabihf`. Flashes the board and streams `defmt` logs |
| Part III | KiCad 10, Python 3 | Only to open or regenerate the production board in `part 3/pcb/` |

Run a chapter's commands from inside that chapter's folder unless its README says otherwise.

## License

The code in this repository is available under the [MIT License](LICENSE).
