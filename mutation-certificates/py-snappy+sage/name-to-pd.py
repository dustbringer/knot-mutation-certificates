import sys
import json
import snappy

def knot_pd(name):
    if name.startswith("Mirror@"):
        name = name[len("Mirror@"):]
        return snappy.Manifold(name).link().mirror().PD_code(min_strand_index=1)
    elif name.endswith("@Mirror"):
        name = name[:-len("@Mirror")]
        return snappy.Manifold(name).link().mirror().PD_code(min_strand_index=1)
    else:
        return snappy.Manifold(name).link().PD_code(min_strand_index=1)

if len(sys.argv) != 2:
    print(f"Error: One arugment is required")
    sys.exit(1)

pd = knot_pd(sys.argv[1])
print(json.dumps(pd, separators=(',', ':')))


