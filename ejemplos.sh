#!/bin/bash
set -eu
export MERIDIAN_EJEMPLOS=1
exec "$(dirname "$0")/meridian-notes"
