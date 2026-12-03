# Chapter 15: Extraction and Cutover

The workspace this chapter builds is in [`crate/`](crate/), as it stood at
the end of the chapter: everything from Chapter 14, plus `cairn-etl`, which
reads V1's Access file with mdbtools and loads it into a Postgres database
of its own (`cairn_v1`), the shadow-mode switch, the month-end comparison
(`compare`), and the manufacturer reconciliation (`reconcile`). The final
workspace is also in [`../part 2/crate/`](../part%202/crate/); this copy
stays as Chapter 15 printed it.

| Folder | What it is |
|---|---|
| `crate/` | The Cairn V2 workspace as of this chapter. Its README says how to run it |
| `outputs/` | Captured output and the PDFs quoted in the chapter. Its README says how each was made |

Reading the Access file needs mdbtools 1.0.1 (`brew install mdbtools` or
`apt install mdbtools`). The comparison and the reconciliation print
through Chapter 14's pipeline, so they need WeasyPrint too.

The tests that need no database:

```sh
cd crate
cargo test --workspace
```

The History file is kept once, in [`../part 2/`](../part%202/). Pass its
path to every command that reads it. The load needs PostgreSQL 17:

```sh
cd crate
H="../../part 2/CairnSystems_History.accdb"
cargo run --release -p cairn-etl -- read "$H"
cargo run --release -p cairn-etl -- defects "$H"
sh dev-v1.sh "$H"        # creates cairn_v1, loads it, turns shadow mode on
export CAIRN_V1_DATABASE_URL=postgres://cairn_owner:cairn_owner_dev@127.0.0.1:5433/cairn_v1
cargo run --release -p cairn-etl -- check "$H"
cargo run --release -p cairn-etl -- shadow status
```

V1's month-end lists come from Access on Windows, through
[`../part 2/MonthEnd/Export-MonthEnd.ps1`](../part%202/MonthEnd/). The
September 2026 export the chapter compares is in
`outputs/v1-month-end/2026-09/`:

```sh
cd crate
DATABASE_URL=$CAIRN_V1_DATABASE_URL cargo run -p cairn-app --bin compare -- \
    2026-09 ../outputs/v1-month-end/2026-09 /tmp/compare
```

The reconciliation needs the manufacturer's side. `ledger-from-history`
writes it from the History file, and the mock serves it:

```sh
cd crate
cargo run --release -p cairn-etl -- ledger-from-history /tmp/ledger.json "$H"
cargo run -p mock-manufacturer -- --ledger /tmp/ledger.json &
DATABASE_URL=$CAIRN_V1_DATABASE_URL cargo run -p cairn-app --bin reconcile -- /tmp/reconcile
```

`cargo run --release -p cairn-etl -- shadow off` is the cutover: it gives
`cairn_app` its writes back, and V2 becomes the system of record.

Everyone in the History file is fictional.
