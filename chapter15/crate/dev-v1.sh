#!/bin/sh
# V1's ten years in a database of their own, cairn_v1, on the dev server
# from dev-db.sh. The placeholder database (cairn) that Chapters 10-14's
# snapshots are baselined on is left alone.
#
#   sh dev-v1.sh            # create it if needed, migrate it, load it
#   sh dev-v1.sh [file]     # load another copy of the History file
#
# Run it again every night of the parallel run: each load replaces the
# last one, in one transaction, and checks itself before it commits.
# It leaves shadow mode on: reps sign in and read, and nobody writes.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
data="$here/.pgdata"
port=${CAIRN_PG_PORT:-5433}
db=cairn_v1

sh "$here/dev-db.sh" >/dev/null
if ! psql -h "$data" -p "$port" -U postgres -tAc \
    "SELECT 1 FROM pg_database WHERE datname = '$db'" | grep -q 1; then
    psql -h "$data" -p "$port" -U postgres -q -v ON_ERROR_STOP=1 <<SQL
CREATE DATABASE $db OWNER cairn_owner;
REVOKE ALL ON DATABASE $db FROM PUBLIC;
GRANT CONNECT ON DATABASE $db TO cairn_app, cairn_auth;
\c $db
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
ALTER SCHEMA public OWNER TO cairn_owner;
SQL
    echo "Created database $db"
fi

url="postgres://cairn_owner:cairn_owner_dev@127.0.0.1:$port/$db"
cd "$here"
DATABASE_URL=$url cargo run -q -p migration -- up
CAIRN_V1_DATABASE_URL=$url cargo run -q --release -p cairn-etl -- load "$@"
CAIRN_V1_DATABASE_URL=$url cargo run -q --release -p cairn-etl -- shadow on
