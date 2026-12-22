# abway

Run newer [Amber](https://amber-lang.com) code on older Amber compilers.

abway does for Amber what Babel and core-js do for JavaScript.
Give it the Amber version you have, and it rewrites newer syntax into syntax that version accepts.
It was called [retrossil](https://github.com/chaotic-ground/retrossil) up to v0.1.0.
It also points imports of standard library functions that version lacks at backported copies.

Under construction. Only Amber 0.5 is a target so far.

## Usage

```sh
cargo run -- --target 0.5 script.ab > script.0.5.ab
```

Features not lowered yet are passed through unchanged. Each one is tracked in an
[issue](https://github.com/chaotic-ground/abway/issues).

## Development

`cargo test` checks each `tests/lowering/<version>/<name>.ab`, written for Amber `<version>`,
against its lowered snapshot `<name>.0.5.ab`. CI also runs both with the matching Amber compilers through
[`scripts/compare.ab`](scripts/compare.ab), an Amber script, and requires the same output.
Run `lefthook install` once to format on commit and test on push.

## License

[LGPL-3.0](LICENSE.md), the same as Amber, because the backports are taken from Amber's standard
library.
The LGPL adds to the GPL-3.0, whose text is in [COPYING](COPYING); ship both with a program that
includes abway.
