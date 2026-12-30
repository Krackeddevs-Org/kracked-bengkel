# Third-party notices

Kracked Bengkel is licensed under GPL-3.0-or-later. It also contains the work of other people. Each part below keeps its own licence. All of them can be used in a GPL project.

## Bengkel, by Danial Alias

The app in `classic/` and the database engine in `crates/records/` started as [Bengkel](https://github.com/enonforetsam/bengkel). Every commit up to and including `073fef8` is Danial Alias's work under the MIT License. His notice is in [LICENSES/MIT-Bengkel.txt](LICENSES/MIT-Bengkel.txt), word for word.

The pages in the new app's starter packs ([packs.rs](crates/model/src/packs.rs)) are adapted from the templates in those commits, under the same notice.

## In the app

| Part | Where | Licence | Notice |
| --- | --- | --- | --- |
| [CodeMirror](https://codemirror.net/) 6 and its packages, by Marijn Haverbeke and others | [codemirror.js](classic/docs/widgets/editor/codemirror.js) | MIT | At the top of the file, for each package |
| [Phosphor Icons](https://github.com/phosphor-icons/core), copyright 2023 Phosphor Icons | [system.js](classic/docs/widgets/system.js) | MIT | At the top of the file |
| [Lucide](https://lucide.dev/) 0.468.0, copyright Cole Bemis 2013-2022 and Lucide Contributors 2022 | [index.html](classic/site/index.html) | ISC | Beside the icons |
| [liquidGL](https://liquidgl.naughtyduk.com), copyright NaughtyDuk | [liquidGL.js](classic/site/vendor/liquidGL/liquidGL.js) | MIT | [LICENSE](classic/site/vendor/liquidGL/LICENSE) |
| Space Grotesk, copyright 2020 The Space Grotesk Project Authors | [web/fonts](classic/web/fonts), [the new app](app/fonts) and [the Rune test](experiments/rune-board/fonts) | SIL OFL 1.1 | [OFL-space-grotesk.txt](classic/web/fonts/OFL-space-grotesk.txt) |
| Plus Jakarta Sans, copyright 2020 The Plus Jakarta Sans Project Authors | [web/fonts](classic/web/fonts) | SIL OFL 1.1 | [OFL-plus-jakarta-sans.txt](classic/web/fonts/OFL-plus-jakarta-sans.txt) |
| JetBrains Mono, copyright 2020 The JetBrains Mono Project Authors | [web/fonts](classic/web/fonts) | SIL OFL 1.1 | [OFL-jetbrains-mono.txt](classic/web/fonts/OFL-jetbrains-mono.txt) |

The packages inside `codemirror.js` are @codemirror/commands 6.11.2, @codemirror/language 6.13.1, @codemirror/state 6.7.6, @codemirror/view 6.44.3, @lezer/common 1.5.7, @lezer/highlight 1.2.5, @marijn/find-cluster-break 1.0.4, style-mod 4.1.5 and w3c-keyname 2.2.8.

The fonts stay under the Open Font License. They are not covered by the GPL.

## In the database engine

`crates/records/database.wasm` is built from the Rust code beside it and the packages in [Cargo.lock](crates/records/Cargo.lock), together with the Rust standard library (copyright The Rust Project Contributors, MIT or Apache-2.0). "Used under" is the licence this project picks where a package offers a choice. Packages marked "build only" help the compiler and are not inside the finished file.

| Package | Version | Offered under | Used under | Copyright |
| --- | --- | --- | --- | --- |
| [displaydoc](https://github.com/yaahc/displaydoc) (build only) | 0.2.7 | MIT OR Apache-2.0 | MIT | The displaydoc authors |
| [form_urlencoded](https://github.com/servo/rust-url) | 1.2.3 | MIT OR Apache-2.0 | MIT | Copyright (c) 2013-2016 The rust-url developers |
| [icu_collections](https://github.com/unicode-org/icu4x) | 2.1.1 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [icu_locale_core](https://github.com/unicode-org/icu4x) | 2.1.1 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [icu_normalizer](https://github.com/unicode-org/icu4x) | 2.1.1 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [icu_normalizer_data](https://github.com/unicode-org/icu4x) | 2.1.1 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [icu_properties](https://github.com/unicode-org/icu4x) | 2.1.2 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [icu_properties_data](https://github.com/unicode-org/icu4x) | 2.1.2 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [icu_provider](https://github.com/unicode-org/icu4x) | 2.1.1 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [idna](https://github.com/servo/rust-url/) | 1.1.0 | MIT OR Apache-2.0 | MIT | Copyright (c) 2013-2025 The rust-url developers |
| [idna_adapter](https://github.com/hsivonen/idna_adapter) | 1.2.1 | Apache-2.0 OR MIT | MIT | Copyright (c) The rust-url developers |
| [itoa](https://github.com/dtolnay/itoa) | 1.0.19 | MIT OR Apache-2.0 | MIT | The itoa authors |
| [litemap](https://github.com/unicode-org/icu4x) | 0.8.3 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [memchr](https://github.com/BurntSushi/memchr) | 2.8.4 | Unlicense OR MIT | MIT | Copyright (c) 2015 Andrew Gallant |
| [percent-encoding](https://github.com/servo/rust-url/) | 2.3.2 | MIT OR Apache-2.0 | MIT | Copyright (c) 2013-2025 The rust-url developers |
| [potential_utf](https://github.com/unicode-org/icu4x) | 0.1.6 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [proc-macro2](https://github.com/dtolnay/proc-macro2) (build only) | 1.0.107 | MIT OR Apache-2.0 | MIT | The proc-macro2 authors |
| [quote](https://github.com/dtolnay/quote) (build only) | 1.0.47 | MIT OR Apache-2.0 | MIT | The quote authors |
| [serde](https://github.com/serde-rs/serde) | 1.0.230 | MIT OR Apache-2.0 | MIT | The serde authors |
| [serde_core](https://github.com/serde-rs/serde) | 1.0.230 | MIT OR Apache-2.0 | MIT | The serde_core authors |
| [serde_derive](https://github.com/serde-rs/serde) (build only) | 1.0.230 | MIT OR Apache-2.0 | MIT | The serde_derive authors |
| [serde_json](https://github.com/serde-rs/json) | 1.0.157 | MIT OR Apache-2.0 | MIT | The serde_json authors |
| [smallvec](https://github.com/smallvec/smallvec) | 1.16.7 | MIT OR Apache-2.0 | MIT | Copyright (c) 2018 The Servo Project Developers |
| [stable_deref_trait](https://github.com/storyyeller/stable_deref_trait) | 1.2.1 | MIT OR Apache-2.0 | MIT | Copyright (c) 2017 Robert Grosse |
| [syn](https://github.com/dtolnay/syn) (build only) | 3.0.10 | MIT OR Apache-2.0 | MIT | The syn authors |
| [synstructure](https://github.com/mystor/synstructure) (build only) | 0.14.0 | MIT | MIT | Copyright 2016 Nika Layzell |
| [tinystr](https://github.com/unicode-org/icu4x) | 0.8.5 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [tinyvec](https://github.com/Lokathor/tinyvec) | 1.13.3 | Zlib OR Apache-2.0 OR MIT | MIT | Copyright (c) 2019 Daniel "Lokathor" Gee |
| [unicode-ident](https://github.com/dtolnay/unicode-ident) (build only) | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | MIT and Unicode-3.0 | Copyright © 1991-2023 Unicode, Inc. |
| [unicode-normalization](https://github.com/unicode-rs/unicode-normalization) | 0.1.26 | (MIT OR Apache-2.0) AND Unicode-3.0 | MIT and Unicode-3.0 | Copyright (c) 2015 The Rust Project Developers; Copyright © 1991-2023 Unicode, Inc. |
| [url](https://github.com/servo/rust-url) | 2.5.9 | MIT OR Apache-2.0 | MIT | Copyright (c) 2013-2025 The rust-url developers |
| [utf8_iter](https://github.com/hsivonen/utf8_iter) | 1.1.0 | Apache-2.0 OR MIT | MIT | The utf8_iter authors |
| [utf_types](https://github.com/hsivonen/utf_types) | 1.0.0 | Apache-2.0 OR MIT | MIT | The utf_types authors |
| [writeable](https://github.com/unicode-org/icu4x) | 0.6.4 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [yoke](https://github.com/unicode-org/icu4x) | 0.8.4 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [yoke-derive](https://github.com/unicode-org/icu4x) (build only) | 0.8.4 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [zerofrom](https://github.com/unicode-org/icu4x) | 0.1.8 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [zerofrom-derive](https://github.com/unicode-org/icu4x) (build only) | 0.1.8 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [zerotrie](https://github.com/unicode-org/icu4x) | 0.2.5 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [zerovec](https://github.com/unicode-org/icu4x) | 0.11.9 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [zerovec-derive](https://github.com/unicode-org/icu4x) (build only) | 0.11.7 | Unicode-3.0 | Unicode-3.0 | Copyright © 2020-2024 Unicode, Inc. |
| [zmij](https://github.com/dtolnay/zmij) | 1.0.23 | MIT | MIT | The zmij authors |

## Licence texts

### MIT License

This text applies to the Rust packages above that are used under MIT, each with the copyright shown in the table.

```text
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### Unicode License v3

```text
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 2020-2024 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.

SPDX-License-Identifier: Unicode-3.0

—

Portions of ICU4X may have been adapted from ICU4C and/or ICU4J.
ICU 1.8.1 to ICU 57.1 © 1995-2016 International Business Machines Corporation and others.
```
