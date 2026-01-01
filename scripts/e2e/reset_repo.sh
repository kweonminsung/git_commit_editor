#!/bin/bash

cd "$(dirname "$0")"

current_branch=$(git branch --show-current)
if [ "$current_branch" != "master" ] && [ "$current_branch" != "main" ]; then
    git checkout master 2>/dev/null || git checkout main 2>/dev/null
fi

git branch | grep -v "master\|main\|\*" | xargs -r git branch -D 2>/dev/null
git update-ref -d HEAD
git clean -fdx
