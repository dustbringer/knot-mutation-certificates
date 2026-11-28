import sys
import traceback
import sqlite3
import snappy

## Read knots from stdin
# In bash run as: `python3 16-isom-signature.py < knotnames.txt`
# - where knotnames.txt is a list with one knot name in each line
# - Empty lines and those beginning with "#" are ignored
names = [
    line.strip()
    for line in sys.stdin
    if line.strip() and not line.lstrip().startswith("#")
]
if not names:
    print("No knot names provided on standard input.", file=sys.stderr)
    sys.exit(1)

## Connect to database file
db = sqlite3.connect("/home/myuser/11-16-isom-signature.sqlite")
db.execute("PRAGMA busy_timeout = 120000")  # Wait up to 10 seconds for locks
# db.execute("""
#     CREATE TABLE IF NOT EXISTS "isom-signature" (
#         isomsig TEXT PRIMARY KEY,
#         trisig TEXT NOT NULL,
#         name TEXT NOT NULL
#     )
# """)

def compute_with_retries(manifold, max_retries=100):
    last_error = None

    for attempt in range(max_retries):
        try:
            if attempt > 0:
                manifold.randomize()

            sig = manifold.isometry_signature(
                of_link=True,
                verified=False,
                ignore_orientation=False
            )
            trisig = manifold.triangulation_isosig()

            return sig, trisig

        except Exception as e:
            last_error = e
            print(
                f"Attempt {attempt + 1}/{max_retries} failed: {e}",
                file=sys.stderr
            )

    raise last_error

values = []
# for kName in names:
#     data = {
#         "sig": None,
#         "sigm": None,
#         "trisig": None,
#         "trisigm": None
#     }
#     try:
#         M = snappy.Manifold(kName)
#         data["sig"]= M.isometry_signature(of_link=True, verified=False, ignore_orientation=False)
#         data["trisig"] = M.triangulation_isosig()
#     except Exception as e:
#         print(f"Could not process {kName}: {e}", file=sys.stderr)
#         traceback.print_exc(file=sys.stderr)
#     
#     try:
#         Mm = snappy.Manifold(kName).link().mirror().exterior()
#         data["sigm"] = Mm.isometry_signature(of_link=True, verified=False, ignore_orientation=False)
#         data["trisigm"] = Mm.triangulation_isosig()
#     except Exception as e:
#         print(f"Could not process {kName}m: {e}", file=sys.stderr)
#         traceback.print_exc(file=sys.stderr)
# 
#     # Append to values
#     sig, sigm = data["sig"], data["sigm"]
#     trisig, trisigm = data["trisig"], data["trisigm"]
# 
#     if sig is not None and sigm is None:
#         values.append((sig, trisig, kName))
# 
#     elif sig is None and sigm is not None:
#         values.append((sigm, trisigm, f"{kName}m"))
# 
#     elif sig is not None and sigm is not None:
#         if sig == sigm:
#             values.append((sig, trisig, kName))
#         else:
#             values.append((sig, trisig, kName))
#             values.append((sigm, trisigm, f"{kName}m"))

for kName in names:
    data = {
        "sig": None,
        "sigm": None,
        "trisig": None,
        "trisigm": None
    }

    try:
        M = snappy.Manifold(kName)
        data["sig"], data["trisig"] = compute_with_retries(M)

    except Exception as e:
        print(f"Could not process {kName}: {e}", file=sys.stderr)
        traceback.print_exc(file=sys.stderr)

    try:
        Mm = snappy.Manifold(kName).link().mirror().exterior()
        data["sigm"], data["trisigm"] = compute_with_retries(Mm)

    except Exception as e:
        print(f"Could not process {kName}m: {e}", file=sys.stderr)
        traceback.print_exc(file=sys.stderr)

    # Append to values
    sig, sigm = data["sig"], data["sigm"]
    trisig, trisigm = data["trisig"], data["trisigm"]

    if sig is not None and sigm is None:
        values.append((sig, trisig, kName))

    elif sig is None and sigm is not None:
        values.append((sigm, trisigm, f"{kName}m"))

    elif sig is not None and sigm is not None:
        if sig == sigm:
            values.append((sig, trisig, kName))
        else:
            values.append((sig, trisig, kName))
            values.append((sigm, trisigm, f"{kName}m"))

db.executemany(
    """
    INSERT OR REPLACE INTO "isom-signature" (isomsig, trisig, name)
    VALUES (?, ?, ?)
    """,
    values,
)

db.commit()
db.close()


