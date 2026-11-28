import regina
import sys
import json

def reduce_r1_r2(link):
    link = Link(link) # copy the link
    changed = True
    while changed:
        changed = False
        for c in link.crossings():
            if link.r1(c) or link.r2(c):
                changed = True
                break
    return link

def stringify(data):
    return json.dumps(data, separators=(',', ':'))

muts = [(line, json.loads(line)) for line in sys.stdin if line.strip()]
# each line looks like {"source":"knot","tangle":[[21,3,22,2],[17,4,1,3],[18,6,19,5],[25,9,26,8],[29,11,30,10],[23,13,24,12],[27,15,28,14],[4,33,5,15],[32,18,16,34],[6,20,7,19],[1,23,2,22],[9,25,10,24],[13,27,14,26],[7,29,8,28],[11,31,12,30],[20,32,21,31]],"complement_tangle":[[33,17,34,16]],"mutation":2,"original_pd":[[2,22,3,21],[3,1,4,34],[5,19,6,18],[8,26,9,25],[10,30,11,29],[12,24,13,23],[14,28,15,27],[15,5,16,4],[17,33,18,32],[19,7,20,6],[22,2,23,1],[24,10,25,9],[26,14,27,13],[28,8,29,7],[30,12,31,11],[31,21,32,20],[33,17,34,16]]}


original_sig = {Link.fromPD(mut["original_pd"]).sig() for _,mut in muts}

seen_sig = original_sig.copy()
for line,mut in muts:
    mutant_sig = Link.fromPD(mut["tangle"] + mut["complement_tangle"]).sig()
    if mutant_sig in seen_sig:
        continue
    seen_sig.add(mutant_sig)
    print(line.strip())

