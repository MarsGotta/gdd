#!/bin/sh
# Stop takes a string decision. Keep the worker's streams separate from that response.
{
  python3 ./hooks/usage.py agy <&3 3<&- >/dev/null 2>&1 &
} 3<&0
printf '{"decision":"allow"}\n'
