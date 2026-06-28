#!/bin/bash
set -eu
export NIVA_EJEMPLOS=1
exec "$(dirname "$0")/niva-docs"
