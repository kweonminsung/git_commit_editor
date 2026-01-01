#!/bin/bash

git commit --allow-empty -m "feat: Initial commit"
sleep 1
git commit --allow-empty -m "feat: Add base feature"
sleep 1

git checkout -b feature/new-ui
git commit --allow-empty -m "feat: Start new UI"
sleep 1
git commit --allow-empty -m "feat: Add components"
sleep 1
git commit --allow-empty -m "fix: Fix UI bugs"
sleep 1

git checkout master
git commit --allow-empty -m "fix: Hotfix on main"
sleep 1
git commit --allow-empty -m "chore: Update config"
sleep 1

git checkout -b bugfix/critical
git commit --allow-empty -m "fix: Critical bug fix"
sleep 1
git commit --allow-empty -m "test: Add tests for fix"
sleep 1

git checkout master
git commit --allow-empty -m "chore: Prepare for merge"
sleep 1
