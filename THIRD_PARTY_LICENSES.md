# Third-party components in this repository

The MIT license in [LICENSE](LICENSE) covers Diktor's own code. The files below keep their own licenses.

## tinyasr

- Files: `vendor/tinyasr` (unmodified sources, commit `c2e03f2`) and the speech model
  `src-tauri/resources/models/en-ru-uk.tzf`
- Source: <https://github.com/dkaraush/tinyasr>
- License: Apache License 2.0, full text in [vendor/tinyasr/LICENSE](vendor/tinyasr/LICENSE)
- Models for other languages are not in this repository: the app downloads them from the tinyasr project on request, under
  the same license
- According to its authors, the models were trained primarily on
  [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (ESPnet,
  [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/))

## Silero VAD

- File: `src-tauri/resources/models/silero_vad.onnx`
- Source: <https://github.com/snakers4/silero-vad>
- License:

```text
MIT License

Copyright (c) 2020-present Silero Team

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
