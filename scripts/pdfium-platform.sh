#!/usr/bin/env bash
# Print the PDFium resource platform folder name for the current OS.
case "$(uname -s)" in
  Darwin) echo macos ;;
  Linux) echo linux-x64 ;;
  *) echo windows-x64 ;;
esac
