#!/bin/sh
# Stop waits for JSON. Give the worker its own output streams and pass through the hook input.
{
  python3 ./hooks/usage.py agy <&3 3<&- >/dev/null 2>&1 &
} 3<&0
printf '{}\n'
