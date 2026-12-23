#!/bin/bash
# Puts the int8 models of chibi-tts, chibi-yomi (with words.tsv) and chibi-asr into <dir> (default: the sample app's
# assets), at the Hugging Face revisions chibi-runtime v0.4.0 pins, and checks their SHA-256 (46 MB in all).
#   scripts/fetch-models.sh [dir]
# The same list is ChibiModels.ALL in the library.
set -euo pipefail
cd "$(dirname "$0")/.."
D=${1:-sample/src/main/assets/chibi}
mkdir -p "$D"
get() { # repo revision path name sha256
  local f="$D/$4"
  if [ -f "$f" ] && echo "$5  $f" | sha256sum -c --status; then echo "ok   $4"; return; fi
  curl -sSfL -o "$f.part" "https://huggingface.co/simulacra-inc/$1/resolve/$2/$3"
  echo "$5  $f.part" | sha256sum -c --status || { echo "SHA-256 mismatch: $4"; rm -f "$f.part"; exit 1; }
  mv "$f.part" "$f"; echo "got  $4"
}
get chibi-tts f1d97065f3bd87586e2af41aef24e9acc8569c95 chibi-runtime/chibi-tts-int8.gguf chibi-tts-int8.gguf 38b778d93e4defa6567f4ecf976be129b7e39ae456b16996d4a2fe670a248b66
get chibi-yomi d76d99c3c193db5bdd3086cb1723e80fb70749fd chibi-runtime/chibi-yomi-int8.gguf chibi-yomi-int8.gguf 340682bf27f951d72f36e963c93589c1267a05eaee698f82f9c539dc345feebc
get chibi-yomi d76d99c3c193db5bdd3086cb1723e80fb70749fd words.tsv words.tsv 81fe65501b38d1428b8b23b721163d4cd80a2add9789f30fa1b66f799c0e5c3e
get chibi-asr bee9f64dd4298ae1edae0ddcab22ff058512387f chibi-runtime/chibi-asr-int8.gguf chibi-asr-int8.gguf bdf20f38572f970f72bda717acc3f0024db5cf0cf1217483dd848fe472cd50f1
