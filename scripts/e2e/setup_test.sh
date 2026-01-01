#!/bin/bash

# Test runner for git commit editor
#
# Usage:
#   bash setup_test.sh case1                   # Setup specific test case
#   bash setup_test.sh case1 --capture         # Capture after state
#   bash setup_test.sh case1 --compare         # Compare before/after
#
# Test cases: case1, case2, case3, case4
#
# Workflow:
#   1. bash setup_test.sh case1               # Creates test repo
#   2. cargo run -- scripts/e2e/test_repo     # Run the editor and make changes
#   3. bash setup_test.sh case1 --capture     # Save the modified state
#   4. bash setup_test.sh case1 --compare     # Generate diff

cd "$(dirname "$0")"

SCRIPT_DIR=$(pwd)
TEST_REPO_DIR="$SCRIPT_DIR/test_repo"
TEST_RESULTS_DIR="$SCRIPT_DIR/test_results"

mkdir -p "$TEST_RESULTS_DIR"

run_test_case() {
    local case_name=$1
    local case_file=$2
    
    rm -rf "$TEST_REPO_DIR"
    mkdir -p "$TEST_REPO_DIR"
    cd "$TEST_REPO_DIR"
    
    git init > /dev/null 2>&1
    git config user.name "Test User"
    git config user.email "test@example.com"
    bash "$SCRIPT_DIR/$case_file" > /dev/null 2>&1
    
    git log --all --pretty=format:"%H|%an|%ae|%ad|%s" --date=iso > "$TEST_RESULTS_DIR/${case_name}_before.txt"
    
    cd "$SCRIPT_DIR"
}

capture_after_state() {
    local case_name=$1
    
    cd "$TEST_REPO_DIR"
    git log --all --pretty=format:"%H|%an|%ae|%ad|%s" --date=iso > "$TEST_RESULTS_DIR/${case_name}_after.txt"
    cd "$SCRIPT_DIR"
}

compare_states() {
    local case_name=$1
    
    if [ -f "$TEST_RESULTS_DIR/${case_name}_after.txt" ]; then
        diff -u "$TEST_RESULTS_DIR/${case_name}_before.txt" "$TEST_RESULTS_DIR/${case_name}_after.txt" > "$TEST_RESULTS_DIR/${case_name}_diff.txt"
    fi
}

MODE="setup"
CASE_NAME=""

# First argument should be the case name
if [ -n "$1" ] && [[ ! "$1" =~ ^-- ]]; then
    CASE_NAME="$1"
    shift
fi

while [[ $# -gt 0 ]]; do
    case $1 in
        --capture)
            MODE="capture"
            shift
            ;;
        --compare)
            MODE="compare"
            shift
            ;;
        *)
            echo "Unknown option: $1"
            echo "Usage: $0 <case_name> [--capture|--compare]"
            echo "Example: $0 case1"
            echo "         $0 case1 --capture"
            exit 1
            ;;
    esac
done

if [ -z "$CASE_NAME" ]; then
    echo "Error: case name is required"
    echo "Usage: $0 <case_name> [--capture|--compare]"
    echo "Available cases: case1, case2, case3, case4"
    exit 1
fi

if [ "$MODE" == "setup" ]; then
    run_test_case "$CASE_NAME" "${CASE_NAME}.sh"
    
elif [ "$MODE" == "capture" ]; then
    capture_after_state "$CASE_NAME"
    
elif [ "$MODE" == "compare" ]; then
    compare_states "$CASE_NAME"
    if [ -s "$TEST_RESULTS_DIR/${CASE_NAME}_diff.txt" ]; then
        echo "Changes detected for '$CASE_NAME'"
        echo "Diff saved to: $TEST_RESULTS_DIR/${CASE_NAME}_diff.txt"
    else
        echo "No changes detected for '$CASE_NAME'"
    fi
fi
