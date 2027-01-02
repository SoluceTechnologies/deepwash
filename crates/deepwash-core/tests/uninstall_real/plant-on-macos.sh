#!/bin/bash
set -euo pipefail

KIND=$1
BUNDLE=/Applications/MadeUpDraw.app
IDENTIFIER=org.deepwash.made-up-draw
AGENT="$HOME/Library/LaunchAgents/$IDENTIFIER.agent.plist"
WORK=$(mktemp -d)

touch /Users/Shared/this-machine-may-lose-everything
mkdir -p "$BUNDLE/Contents/MacOS" "$HOME/Library/LaunchAgents" "$HOME/Library/Caches/$IDENTIFIER"
plutil -create xml1 "$HOME/Library/Preferences/$IDENTIFIER.plist"
echo 'int pause(void); int main(void) { for (;;) pause(); }' > "$WORK/wait.c"
cc -o "$BUNDLE/Contents/MacOS/draw" "$WORK/wait.c"
cc -o "$BUNDLE/Contents/MacOS/helper" "$WORK/wait.c"
plutil -create xml1 "$BUNDLE/Contents/Info.plist"
plutil -insert CFBundleIdentifier -string "$IDENTIFIER" "$BUNDLE/Contents/Info.plist"
plutil -insert CFBundleExecutable -string draw "$BUNDLE/Contents/Info.plist"
plutil -insert CFBundleShortVersionString -string 1.0 "$BUNDLE/Contents/Info.plist"
cp -R "$BUNDLE" /Applications/MadeUpNotes.app
plutil -replace CFBundleIdentifier -string org.deepwash.made-up-notes \
  /Applications/MadeUpNotes.app/Contents/Info.plist

plutil -create xml1 "$AGENT"
plutil -insert Label -string "$IDENTIFIER.agent" "$AGENT"
plutil -insert ProgramArguments -array "$AGENT"
plutil -insert ProgramArguments.0 -string "$BUNDLE/Contents/MacOS/helper" "$AGENT"
plutil -insert KeepAlive -bool true "$AGENT"
launchctl bootstrap "gui/$(id -u)" "$AGENT"
for _ in $(seq 50); do
  pgrep -f "$BUNDLE/Contents/MacOS/helper" > /dev/null && break
  sleep 0.1
done
pgrep -f "$BUNDLE/Contents/MacOS/helper"

if [ "$KIND" = open ]; then
  nohup "$BUNDLE/Contents/MacOS/draw" > /dev/null 2>&1 &
  sleep 1
  pgrep -f "$BUNDLE/Contents/MacOS/draw"
fi
