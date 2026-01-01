#!/bin/bash

# Test runner for git commit editor
#
# Usage:
#   bash run_tests.sh                          # Setup all test cases
#   bash run_tests.sh --case case1             # Setup specific test case
#   bash run_tests.sh --capture                # Capture after state for all cases
#   bash run_tests.sh --capture --case case1   # Capture after state for specific case
#   bash run_tests.sh --compare                # Compare before/after for all cases
#   bash run_tests.sh --compare --case case1   # Compare before/after for specific case
#
# Workflow:
#   1. bash run_tests.sh                      # Creates test repo and saves initial state
#   2. cargo run -- $SCRIPT_DIR/test_repo     # Run the editor and make changes
#   3. bash run_tests.sh --capture            # Save the modified state
#   4. bash run_tests.sh --compare            # Generate diff files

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
SPECIFIC_CASE=""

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
        --case)
            SPECIFIC_CASE="$2"
            shift 2
            ;;
        *)
            echo "Unknown option: $1"
            echo "Usage: $0 [--capture|--compare] [--case <case_name>]"
            exit 1
            ;;
    esac
done

if [ "$MODE" == "setup" ]; then
    if [ -n "$SPECIFIC_CASE" ]; then
        run_test_case "$SPECIFIC_CASE" "${SPECIFIC_CASE}.sh"
    else
        run_test_case "case1" "case1.sh"
        run_test_case "case2" "case2.sh"
        run_test_case "case3" "case3.sh"
        run_test_case "case4" "case4.sh"
    fi
    
elif [ "$MODE" == "capture" ]; then
    if [ -n "$SPECIFIC_CASE" ]; then
        capture_after_state "$SPECIFIC_CASE"
    else
        capture_after_state "case1"
        capture_after_state "case2"
        capture_after_state "case3"
        capture_after_state "case4"
    fi
    
elif [ "$MODE" == "compare" ]; then
    if [ -n "$SPECIFIC_CASE" ]; then
        compare_states "$SPECIFIC_CASE"
    else
        compare_states "case1"
        compare_states "case2"
        compare_states "case3"
        compare_states "case4"
    fi
fi
