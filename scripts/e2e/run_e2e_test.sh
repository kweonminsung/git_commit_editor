#!/bin/bash

# E2E automated test runner
# Runs full test cycle: setup -> run editor with automation -> capture -> compare
#
# Usage:
#   bash run_e2e_test.sh case1    # Run automated test for case1
#   bash run_e2e_test.sh case2    # Run automated test for case2

cd "$(dirname "$0")"

SCRIPT_DIR=$(pwd)
TEST_REPO_DIR="$SCRIPT_DIR/test_repo"
PROJECT_ROOT="$SCRIPT_DIR/../.."

if [ -z "$1" ]; then
    echo "Error: case name is required"
    echo "Usage: $0 <case_name>"
    echo "Available cases: case1, case2, case3, case4"
    exit 1
fi

CASE_NAME="$1"

echo "=========================================="
echo "Running E2E test: $CASE_NAME"
echo "=========================================="
echo ""

# Step 1: Setup test repository
echo "[1/4] Setting up test repository..."
bash setup_test.sh "$CASE_NAME"
if [ $? -ne 0 ]; then
    echo "Error: Failed to setup test case"
    exit 1
fi
echo ""

# Step 2: Run editor with automation
echo "[2/4] Running editor with automation..."
cd "$PROJECT_ROOT"

if command -v expect &> /dev/null; then
    expect "$SCRIPT_DIR/${CASE_NAME}.exp" "$TEST_REPO_DIR"
    if [ $? -ne 0 ]; then
        echo "Error: Editor automation failed"
        exit 1
    fi
else
    echo "Error: 'expect' not found"
    echo "Install expect to run automated tests"
    exit 1
fi
echo ""

# Step 3: Capture after state
echo "[3/4] Capturing after state..."
cd "$SCRIPT_DIR"
bash setup_test.sh "$CASE_NAME" --capture
if [ $? -ne 0 ]; then
    echo "Error: Failed to capture after state"
    exit 1
fi
echo ""

# Step 4: Compare states
echo "[4/4] Comparing states..."
bash setup_test.sh "$CASE_NAME" --compare
if [ $? -ne 0 ]; then
    echo "Error: Failed to compare states"
    exit 1
fi
echo ""

echo "=========================================="
echo "E2E test completed: $CASE_NAME"
echo "=========================================="
echo "Check test_results/${CASE_NAME}_*.txt for details"
