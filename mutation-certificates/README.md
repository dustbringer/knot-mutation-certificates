# Mutation certificate generating code

The bits and pieces can be chained together to produce a list of mutants for a knot. The pieces are described below


## `knot-data-mutants`
All the rust programs are found in `knot-data-mutants/examples`. To run them, you can use `cargo run --example `, e.g.
```bash
$ cargo run --example mutants # [...cli arguments]
```
- This will fetch dependencies, compile the program and run it.
- The reader may use `cargo build --release --example mutants` to build a release-optimised executable. The executable will be under `./knot-data-mutants/target/release/examples/mutants`.


Details of the scripts

- `mutants.rs`
	- This script enumerates all mutant PDs for the supplied PD. By default it does not compute trivial mutations, thats if the tangle or its complement is a single crossing.
	- Details
		- *args*: the main argument is a PD
			- other options can be found by running `cargo run --example mutants` with no arguments
		- *output*: a json object containing the mutation data on each line
			- `source`: one of "knot" or "mirror" depending on which PD the mutant was derived from
			- `original_tangle`: tangle of original PD that is mutated
			- `original_tangle_boundary`: boundary of `original_tangle` (to orient the mutation options)
				- we read the orientation as [NW, NE, SE, SW]
			- `tangle`: tangle after mutation
			- `complement_table`: complement of `original_tangle` in the source PD, `tangle` in the output PD
			- `mutation`: an integer in {0,1,2}. The orientation is with respect to `original_tangle_boundary`
				- `0`: 180 Sphere rotation on normal axis of plane
				- `1`: 180 Sphere rotation on "vertical" axis of plane
				- `2`: 180 Sphere rotation on "horizontal" axis of plane
			- `original_pd`: the original PD (this is `original_tangle + complement_table` as lists)
		- *example*
		```bash
		# with h=1
		$ cargo run --example mutants -- --include-original [[2,6,3,5],[3,1,4,8],[6,2,7,1],[7,5,8,4]]
		{"source":"knot","original_tangle":[[2,6,3,5],[6,2,7,1]],"original_tangle_boundary":[7,1,3,5],"tangle":[[2,6,7,1],[6,2,3,5]],"complement_tangle":[[3,1,4,8],[7,5,8,4]],"mutation":0,"original_pd":[[2,6,3,5],[3,1,4,8],[6,2,7,1],[7,5,8,4]]}
		```

- `regina_rewrite_height.rs`
	- This is a copy of regina's PD rewrite function, with the signature tweaked to distinguish PDs from their mirrors.
	- Details
		- *args*: the necessary argument is a PD (with the `--pd` flag) and a height (with the `--height` flag)
			- other options can be found by running `cargo run --example regina_rewrite_height` with no arguments
		- *output*: 
			- one rewrite per line
				- with no options, the `pd` field give the rewritten PD
				- with `--pd-only`, just one PD per line
			- the last line is a summary of the rewrites, it is written to `stderr`, so one can redirect only the rewrite data to another file. Use the `--quiet` option to suppress this.
		- *example*
		```bash
		$ cargo run --example regina_rewrite_height -- --pd [[1,5,2,4],[3,1,4,6],[5,3,6,2]] --height 1
		{"id":2,"signature":"0417fb5006","pd":[[5,2,1,7],[6,4,3,2],[4,6,5,8],[3,8,7,1]],"source_signature":"0417fb5006","first_height":1}
		{"original_crossings":3,"height":1,"ceiling":4,"distinguish_mirrors":true,"excluded_lower":1,"start":0,"end":null,"skipped":0,"emitted":1,"diagrams":6,"reduced":2,"steps":116,"exhausted":true}

		$ cargo run --example regina_rewrite_height -- --pd [[1,5,2,4],[3,1,4,6],[5,3,6,2]] --height 1 --pd-only --quiet
		[[5,2,1,7],[6,4,3,2],[4,6,5,8],[3,8,7,1]]
		```

## `regina` (python)

- `knot-rewrite.py`
	- This script uses regina to rewrite a PD at some height. With the specified height, it will first compute lower heights and omit PDs appearing in lower height from the output. The desired `height` is to be specified in the script.
	- Details
		- *args*: a PD
		- *output*: to `stdout`, a rewritten PD per line
		- *example*
		```bash
		# with h=1
		$ regina-python knot-rewrite.py "[[1,5,2,4],[3,1,4,6],[5,3,6,2]]"
		[[2,6,3,5],[3,1,4,8],[6,2,7,1],[7,5,8,4]]
		```

- `remove-duplicate-mutants.py`
	- This script uses regina's PD signature to remove duplicate PDs from the mutant output.
	- Details
		- *args*: in `stdin`, a list of mutations (one per line) outputted from `knot-data-mutants/examples/mutants.rs` with `--include-original`
		- *output*: to `stdout`, a rewritten PD per line
		- *example*
		```bash
		$ regina-python remove-duplicate-mutants.py
		<output from mutant.rs>
		<trimmed list from the inputs>
		```

## `snapPy` + `sage` (python)
These scripts are intended to be run with the `snapPy` python package, and also with `sage` whenever isometry signature has `verified=True`.

- `name-to-pd.py`
	- Converts a knot name to its PD with `snapPy`. The list of knot names up to 16 crossings are included in `knot_names_3-10.txt` and `knot_names_11-16.txt`. These do not contain mirrors.
	- To get the mirrored knot, add the prefix `Mirror@` or the suffix `@Mirror` (of course, you shouldn't do both).
	- Details
		- *args*: a knot name, e.g. `3a1`
		- *output*: to `stdout`, a PD e.g. `[[4,2,5,1],[2,6,3,5],[6,4,1,3]]`
		- *example*
		```bash
		$ python name-to-pd.py "3a1"
		[[4,2,5,1],[2,6,3,5],[6,4,1,3]]
		```

- `isom-signature.py` and `isom-signature-unverif.py`
	- The `sqlite3` databases can be created with the `isom-signature-initdb.sh` script. If you are not running a linux operating system, the sql schema can be found within the file. If you're using linux but don't have `bash`, you likely don't need any instructions anyway.
	- The db file location (appearing as `/home/myuser/11-16-isom-signature.sqlite` in the file) should be replaced with the database.
	- The script `isom-signature.py` requires `sage`.
	- Details
		- *args*: in `stdin`, a list of knot names (one per line).
		- *output*: nothing in `stdout`. The database from `isom-signature-initdb.sh` will be updated with those knots that can be computed.
		- *example*
		```bash
		$ python isom-signature.py
		<list of knot names>
		# <--(no output)>
		```

- `mutant-rdbig-isom-signature.py` and `mutant-rdbig-isom-signature-unverif.py`
	- Identifies knots in a list of mutants. 
	- The working directory (appearing as `/home/myuser` in the file) should be replaced with the real working directory.
	- The script `mutant-rdbig-isom-signature.py` requires `sage`.
	- Details
		- *args*: all the command line arguments are for bookkeeping and naming the output file
			- kname: name of the source knot
			- batch_start: a number
			- batch_end: a number
			- outfolder (optional): a folder
			- In `stdin`, a list of mutations from `mutants.rs` with `--include-original` (rust). Note that this script expects less than is in the output, so it will run as long as the fields it expects are present.
		- *output*: to a file (specified as `{folder}/{outfolder}/{kname}-{batch_start}-{batch_end}.txt`) a list of identified mutants
			- each line is `;` separated values: `<output of M.identify()>;<isomsig of mutation>;<copy of raw json from stdin>`
		- *example*
		```bash
		$ python mutant-rdbig-isom-signature.py "3a1" 0 10 
		<list of mutations>
		# <--(no output)>
		```

