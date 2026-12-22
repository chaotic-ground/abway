# abway

Run newer [Amber](https://amber-lang.com) code on older Amber compilers.

abway does for Amber what Babel and core-js do for JavaScript, in both directions.
Lowering rewrites newer syntax into syntax an older compiler accepts, and points imports of
standard library functions that version lacks at backported copies.
Raising rewrites code written for an older compiler so a newer one runs it the same way, so
programs can use libraries written for older Amber.
It was called [retrossil](https://github.com/chaotic-ground/retrossil) up to v0.1.0.

Under construction. Lowering goes from Amber 0.6 to 0.5, and raising from 0.3.5, 0.4 or 0.5 to 0.6.

## Usage

```sh
cargo run -- --target 0.5 script.ab > script.0.5.ab
cargo run -- --from 0.5 --to 0.6 old.ab > old.0.6.ab
```

Features not lowered yet are passed through unchanged. Each one is tracked in an
[issue](https://github.com/chaotic-ground/abway/issues).

The library has the same two entry points, `abway::lower` and `abway::raise`, which take and
return the source of one file. Raising needs the exact version the code was written for, as some
rewrites change what newer code does. It changes only imports of standard library functions that
were renamed, removed or changed, and puts a copy of each removed or changed one it needs into
the file.

## Development

`cargo test` checks each `tests/lowering/<version>/<name>.ab` and `tests/raising/<version>/<name>.ab`,
written for Amber `<version>`, against its converted snapshots `<name>.<to>.ab`. CI also runs both
with the matching Amber compilers through [`scripts/compare.ab`](scripts/compare.ab), an Amber
script, and requires the same output.
Run `lefthook install` once to format on commit and test on push.

## License

[LGPL-3.0](LICENSE.md), the same as Amber, because the backports are taken from Amber's standard
library.
The LGPL adds to the GPL-3.0, whose text is in [COPYING](COPYING); ship both with a program that
includes abway.
