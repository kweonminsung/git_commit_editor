#!/bin/bash

git commit --allow-empty -m "feat: Initial commit"
sleep 1
git commit --allow-empty -m "feat: Add base feature"
sleep 1

git checkout -b feature/awesome
git commit --allow-empty -m "feat: Start awesome feature"
sleep 1
git commit --allow-empty -m "feat: Implement part 1"
sleep 1

git checkout master
git commit --allow-empty -m "fix: Fix bug on master"
sleep 1
git commit --allow-empty -m "chore: Update dependencies"
sleep 1

git checkout feature/awesome
git commit --allow-empty -m "feat: Implement part 2"
sleep 1
git commit --allow-empty -m "test: Add tests"
sleep 1

git checkout master
git merge feature/awesome --no-ff -m "Merge feature/awesome into master"
sleep 1

git commit --allow-empty -m "chore: Post-merge cleanup"
sleep 1
