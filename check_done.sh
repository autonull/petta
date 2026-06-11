#!/bin/bash
while true; do
  if grep -q "Experiments finished" exp.log; then
    echo "Done!"
    break
  fi
  sleep 5
done
