"""Stream a private, transactional psql import from a read-only SQLite snapshot."""
import argparse
import os
from pathlib import Path
import sqlite3

SCHEMA = sorted((Path(__file__).resolve().parents[1] / "migrations").glob("*.sql"))
# Force a new sign-in on the destination. Never transfer live session tokens.
TABLES = {
    "accounts": "id,email,name,password_hash,recovery_hash,created",
    "campaigns": "id,owner_id,title,invite,state,game_minute,tick_ms,finished,archived,updated",
    "seats": "campaign_id,account_id,region,seen_ms",
    "suspended_accounts": "account_id",
    "hidden_games": "campaign_id,account_id",
    "purchases": "id,account_id,mode,coins,cents,checkout,created",
    "ledger": "id,account_id,mode,amount,purchase_id,campaign_id,description,created",
    "adjustments": "id,account_id,mode,amount,kind,purchase_id,reason,created",
    "payments": "purchase_id,intent",
    "orders": "purchase_id,product,price,currency,status,updated",
    "identities": "account_id,uid,google,verified,password,changed_ms",
    "user_names": "name,account_id",
    "outbox": "kind,id,note,due,tries,version",
    "paces": "campaign_id,pace",
    "speeds": "campaign_id,rate",
    "public_games": "campaign_id,about,places,boosts,joining",
    "lessons": "account_id,lesson,goal,state,tick_ms,finished",
    "admins": "account_id,created",
    "settings": "name,value",
    "audit": "id,created,actor,account_id,campaign_id,action,detail",
}

def copy_value(value):
    if value is None:
        return r"\N"
    return (str(value).replace("\\", "\\\\").replace("\t", "\\t")
            .replace("\n", "\\n").replace("\r", "\\r"))

def export(source, output):
    db = sqlite3.connect(source.resolve().as_uri() + "?mode=ro", uri=True)
    try:
        db.execute("BEGIN")
        if db.execute("PRAGMA integrity_check").fetchone()[0] != "ok" or db.execute("PRAGMA foreign_key_check").fetchone():
            raise ValueError("Database integrity check failed")
        with output.open("x", encoding="utf-8", newline="\n") as out:
            out.write("\\set ON_ERROR_STOP on\nBEGIN;\nSET client_encoding='UTF8';\n")
            out.write("CREATE SCHEMA risorgimento;\nREVOKE ALL ON SCHEMA risorgimento FROM PUBLIC;\n")
            out.write("SET LOCAL search_path=risorgimento,pg_catalog;\n")
            for schema in SCHEMA:
                out.write(schema.read_text(encoding="utf-8") + "\n")
            for table, columns in TABLES.items():
                out.write(f"COPY {table} ({columns}) FROM STDIN;\n")
                for row in db.execute(f"SELECT {columns} FROM {table}"):
                    out.write("\t".join(map(copy_value, row)) + "\n")
                out.write("\\.\n")
            out.write("COMMIT;\n")
    finally:
        db.close()

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("database", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    os.umask(0o077)
    export(args.database, args.output)
