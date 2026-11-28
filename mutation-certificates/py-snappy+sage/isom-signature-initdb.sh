#!/bin/bash

maindir="$HOME"
dbfile="${maindir}/11-16-isom-signature.sqlite"
# dbfile="${maindir}/11-16-isom-signature-unverif.sqlite"

table="isom-signature"

sqlite3 "$dbfile" <<SQL
PRAGMA journal_mode=WAL;
PRAGMA busy_timeout=10000;

CREATE TABLE IF NOT EXISTS "$table" (
    isomsig TEXT PRIMARY KEY,
    trisig TEXT NOT NULL,
    name TEXT NOT NULL
);
SQL

