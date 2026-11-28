import sys
import time
import json
import sqlite3
import snappy

kname = sys.argv[1]
batch_start = sys.argv[2]
batch_end = sys.argv[3]

outfolder = sys.argv[4] if len(sys.argv) > 4 else "rd1-big/out"

folder = "/home/myuser"
#folder = sys.argv[2] if len(sys.argv) > 2 else "/home/myuser"


muts = [json.loads(line) for line in sys.stdin if line.strip()]
# each line looks like {"source":"knot","tangle":[[21,3,22,2],[17,4,1,3],[18,6,19,5],[25,9,26,8],[29,11,30,10],[23,13,24,12],[27,15,28,14],[4,33,5,15],[32,18,16,34],[6,20,7,19],[1,23,2,22],[9,25,10,24],[13,27,14,26],[7,29,8,28],[11,31,12,30],[20,32,21,31]],"complement_tangle":[[33,17,34,16]],"mutation":2,"original_pd":[[2,22,3,21],[3,1,4,34],[5,19,6,18],[8,26,9,25],[10,30,11,29],[12,24,13,23],[14,28,15,27],[15,5,16,4],[17,33,18,32],[19,7,20,6],[22,2,23,1],[24,10,25,9],[26,14,27,13],[28,8,29,7],[30,12,31,11],[31,21,32,20],[33,17,34,16]]}

time_start = time.time()

outputs = []
seen = set()
for mut in muts:
    line = []
    try:
        # print(mut["mutated_tangle"] + mut["complement_tangle"]["pd"])
        K = snappy.Link(mut["tangle"] + mut["complement_tangle"])
        M = K.exterior()

        ident = M.identify()
        line.append(json.dumps([m.name() for m in ident]))

        sig = M.isometry_signature(of_link=True, verified=False, ignore_orientation=False)
        line.append(sig)
        #trisig = M.triangulation_isosig()


    except Exception as e:
        print(f"Could not process {mut}: {e}", file=sys.stderr)
        line.append(f"ERROR {type(e).__name__} :: {e}")
        continue

    # discard duplicates
    if sig in seen:
        continue
    seen.add(sig)

    outputs.append(f"{";".join(line)};{json.dumps(mut)}")

## timing
# time_diff = time.time() - time_start
time_diff = int((time.time() - time_start) * 1000)
time_start = int(time_start * 1000)

## write to a file
with open(f"{folder}/{outfolder}/{kname}-{batch_start}-{batch_end}.txt", "w") as file:
    file.writelines(line + "\n" for line in outputs)


