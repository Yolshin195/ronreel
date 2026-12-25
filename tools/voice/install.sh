#!/bin/sh
# Голос Claude для роликов: Piper и русский голос в ~/.ronreel/voice.
# Нужен python3 (на Mac он есть вместе с Xcode Command Line Tools).
# Удалить: стереть папку ~/.ronreel/voice.
set -e
DIR="$HOME/.ronreel/voice"
VOICE="${1:-dmitri}" # dmitri, denis, irina, ruslan
mkdir -p "$DIR"
[ -x "$DIR/bin/python3" ] || python3 -m venv "$DIR"
"$DIR/bin/python3" -m pip install --quiet --upgrade pip
"$DIR/bin/python3" -m pip install --quiet "piper-tts==1.9.2"
"$DIR/bin/python3" -m piper.download_voices --data-dir "$DIR" "ru_RU-$VOICE-medium"
echo "Привет! Я Клод, теперь у меня есть голос." |
    "$DIR/bin/piper" -m "ru_RU-$VOICE-medium" --data-dir "$DIR" -f "$DIR/hello.wav"
echo "Готово: $DIR"
# На Mac сразу послушать.
if command -v afplay >/dev/null; then afplay "$DIR/hello.wav"; fi
