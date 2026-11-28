import regina
import sys

pd = sys.argv[1]
#pd = "[[11,1,12,32],[1,15,2,14],[15,3,16,2],[24,4,25,3],[4,22,5,21],[20,6,21,5],[6,26,7,25],[26,8,27,7],[8,20,9,19],[22,10,23,9],[10,24,11,23],[29,13,30,12],[13,29,14,28],[27,17,28,16],[17,31,18,30],[31,19,32,18]]"
L = Link(pd)

height = 1
threads = 1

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

count = 0
seen_sig = set([L.sig()])
def save(sig, link):
    seen_sig.add(sig)
    return False
L.rewrite(height-1, threads, save) # remove ones we've seen before

def print_rewrite(signature, diagram):
    diagram = reduce_r1_r2(diagram)
    signature = diagram.sig()

    #return if seen PD already
    if signature in seen_sig:
        return False
    seen_sig.add(signature)

    #print("sig:", signature, "\ndiag:", diagram)
    print(str(diagram.pdData()).replace(" ",""))

    ## Stop after _
    #if count > 10:
    #    return True

    return False

found = L.rewrite(height, threads, print_rewrite) 
