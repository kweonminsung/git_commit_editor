#!/bin/bash

git commit --allow-empty -m "feat: Project start"
sleep 1
git commit --allow-empty -m "feat: Initial setup"
sleep 1

git checkout -b develop
git commit --allow-empty -m "feat: Develop branch setup"
sleep 1

git checkout -b feature/module-a
git commit --allow-empty -m "feat: Module A - part 1"
sleep 1
git commit --allow-empty -m "feat: Module A - part 2"
sleep 1

git checkout develop
git checkout -b feature/module-b
git commit --allow-empty -m "feat: Module B - part 1"
sleep 1
git commit --allow-empty -m "feat: Module B - part 2"
sleep 1

git checkout develop
git merge feature/module-a --no-ff -m "Merge module A into develop"
sleep 1

git checkout feature/module-b
git commit --allow-empty -m "feat: Module B - part 3"
sleep 1

git checkout master
git commit --allow-empty -m "fix: Critical hotfix"
sleep 1

git checkout develop
git merge feature/module-b --no-ff -m "Merge module B into develop"
sleep 1
git commit --allow-empty -m "test: Integration tests"
sleep 1

git checkout master
git merge develop --no-ff -m "Release: Merge develop into master"
sleep 1
