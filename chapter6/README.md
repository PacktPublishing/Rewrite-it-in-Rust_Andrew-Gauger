# Chapter 6: The File Nobody Could Touch

`CairnSystems1.accdb` is the Access database the chapter describes: 43 MB, ten years of fictional history, 264,440 rows across 15 tables. It is the same file as [`../part 2/CairnSystems_History.accdb`](../part%202/), copied here so this folder stands on its own. Do not confuse it with `part 2/CairnSystems1.accdb`, the small sample-data database Chapter 8 opens.

`export-demo/` runs the naive "just export it to a real database" path for real: it copies `CairnSystems1.accdb` into a throwaway PostgreSQL cluster and runs the chapter's queries against it. `vba/` holds `CairnBuild.bas`, the exported VBA that creates the database, its tables, and its forms inside Access.

```sh
export-demo/run.sh                      # uses CairnSystems1.accdb
export-demo/run.sh path/to/other.accdb
python3 export-demo/rounding.py
```

The cluster starts in a temporary directory on port 55432 and is removed at the end, so it never touches a PostgreSQL server you already run. `output.txt` and `rounding-output.txt` are the captured runs. Run both commands from this folder.

## Requirements

- `mdbtools`, which reads the Access file without Access. The captured run used 1.0.1; 1.0.0 gives the same results.
- PostgreSQL, with `initdb`, `pg_ctl` and `psql` on your `PATH`. The rest of Part II uses PostgreSQL 17, so install that; 14 and 18 give the same results here.
- `bash`, to run `run.sh`.
- Python 3, standard library only, to run `rounding.py`.

Run both scripts as your normal user. `initdb` refuses to run as root.

### macOS

With [Homebrew](https://brew.sh):

```sh
brew install mdbtools postgresql@17
echo 'export PATH="$(brew --prefix postgresql@17)/bin:$PATH"' >> ~/.zshrc
exec zsh
```

`postgresql@17` is keg-only, so Homebrew does not put it on your `PATH` by itself; the second line does. Python 3 ships with the Xcode Command Line Tools (`xcode-select --install`).

### Ubuntu and Debian

Ubuntu 24.04 packages PostgreSQL 16, so add the PostgreSQL project's own repository for 17:

```sh
sudo apt install -y mdbtools postgresql-common python3
sudo /usr/share/postgresql-common/pgdg/apt.postgresql.org.sh -y
sudo apt install -y postgresql-17
echo 'export PATH="/usr/lib/postgresql/17/bin:$PATH"' >> ~/.bashrc
exec bash
```

Debian's packages keep `initdb` and `pg_ctl` in `/usr/lib/postgresql/17/bin` rather than on the `PATH`; the fourth line adds that folder. The package also starts a system PostgreSQL service on port 5432. The script ignores it.

### Fedora

```sh
sudo dnf install -y mdbtools postgresql-server python3
```

Fedora's `postgresql-server` puts `initdb`, `pg_ctl` and `psql` in `/usr/bin`. There is no service to start; the script runs its own cluster.

### Windows

`mdbtools` does not build for Windows, and `run.sh` is a `bash` script. Use [WSL](https://learn.microsoft.com/windows/wsl/install) with Ubuntu:

```powershell
wsl --install -d Ubuntu
```

Then, inside the Ubuntu shell, follow the Ubuntu steps above and clone this repository there. To look at the database the way Cairn's staff saw it, open `CairnSystems1.accdb` in Microsoft Access 2010 or later on the Windows side. Access is not needed to run the scripts.

## Checking the install

```sh
mdb-schema --version
initdb --version
pg_ctl --version
psql --version
python3 --version
```

All five should print a version. If `initdb` or `pg_ctl` is not found, the PostgreSQL `bin` folder is not on your `PATH` yet; open a new terminal after the `PATH` line above.
