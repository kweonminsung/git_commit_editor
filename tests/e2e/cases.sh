# Git fixtures and assertions for each terminal scenario.

commit_file() {
    local file_path=$1 message=$2 author_date=$3 committer_date=${4:-$3}
    printf '%s\n' "$message" > "$file_path"
    git add -- "$file_path"
    GIT_AUTHOR_DATE=$author_date GIT_COMMITTER_DATE=$committer_date git commit -qm "$message"
}

assert_equal() {
    local expected=$1 actual=$2 description=$3
    if [[ $actual != "$expected" ]]; then
        printf '%s\nExpected: %s\nActual:   %s\n' "$description" "$expected" "$actual" >&2
        return 1
    fi
}

assert_git() {
    local expected=$1 actual
    shift
    actual=$(git "$@")
    assert_equal "$expected" "$actual" "git $*"
}

git_object_ids() {
    git cat-file --batch-all-objects --batch-check='%(objectname)' | LC_ALL=C sort
}

run_editor() {
    local scenario=$1
    shift
    expect "$script_dir/drive_editor.exp" "$binary" "$PWD" ../terminal.log "$scenario" "$@"
}

assert_startup_error() {
    local path=$1 expected=$2 log_path=$3 exit_status=0 output
    "$binary" "$path" </dev/null >"$log_path" 2>&1 || exit_status=$?
    assert_equal 1 "$exit_status" "Exit code for gitedit $path"
    output=$(cat "$log_path")
    if [[ $output != *"$expected"* || $output == *$'\033'* ]]; then
        printf 'Expected "%s" without terminal control sequences in %s.\n' "$expected" "$log_path" >&2
        return 1
    fi
}

startup_errors() {
    mkdir '../plain directory'
    assert_startup_error '../missing directory' 'The specified path does not exist:' ../missing-path.log
    assert_startup_error '../plain directory' 'Failed to open Git repository at' ../not-a-repository.log
    assert_startup_error "$PWD" 'Failed to initialize terminal:' ../not-a-terminal.log
}

empty_repository() {
    run_editor empty_repository
    assert_git refs/heads/main symbolic-ref HEAD
    assert_git '' for-each-ref
}

paste_message() {
    local tip_oid
    commit_file tip.txt 'original' '2025-01-01T00:00:00+00:00'
    tip_oid=$(git rev-parse HEAD)

    run_editor paste_message "$tip_oid"

    assert_git $'original pasted subject\n\n한글 body' show -s --format=%B main
}

narrow_confirm() {
    local original_oid signed_oid original_object_ids
    commit_file tip.txt 'signed message' '2025-01-01T00:00:00+00:00'
    original_oid=$(git rev-parse HEAD)
    signed_oid=$(git cat-file commit HEAD | awk '
        /^$/ && !body {
            print "gpgsig -----BEGIN PGP SIGNATURE-----"
            print " test fixture"
            print " -----END PGP SIGNATURE-----"
            body = 1
        }
        { print }
    ' | git hash-object -w -t commit --stdin)
    git update-ref refs/heads/main "$signed_oid" "$original_oid"
    original_object_ids=$(git_object_ids)

    run_editor narrow_confirm "$signed_oid"

    assert_git "$signed_oid" rev-parse main
    assert_equal "$original_object_ids" "$(git_object_ids)" 'Git objects after cancelling in a narrow terminal'
}

single_message() {
    local root_oid root_tree_oid root_identities tip_tree_oid
    commit_file root.txt 'root commit' '2025-01-01T01:00:00+01:00' '2024-12-31T19:00:00-05:00'
    root_oid=$(git rev-parse HEAD)
    root_tree_oid=$(git rev-parse 'HEAD^{tree}')
    root_identities=$(git show -s --format='%an|%ae|%aI|%cn|%ce|%cI' HEAD)
    commit_file tip.txt 'tip commit' '2025-01-02T00:00:00+00:00'
    tip_tree_oid=$(git rev-parse 'HEAD^{tree}')

    run_editor single_message "$root_oid"

    assert_git 'root commit edited' show -s --format=%B 'main^'
    assert_git 'tip commit' show -s --format=%B main
    assert_git "$root_identities" show -s --format='%an|%ae|%aI|%cn|%ce|%cI' 'main^'
    assert_git "$root_tree_oid" rev-parse 'main^^{tree}'
    assert_git "$tip_tree_oid" rev-parse 'main^{tree}'
}

single_date() {
    local tip_oid tip_tree_oid
    commit_file tip.txt 'keep this message' '2025-01-31T15:55:00+09:00' '2025-01-31T01:02:05-05:00'
    tip_oid=$(git rev-parse HEAD)
    tip_tree_oid=$(git rev-parse 'HEAD^{tree}')

    run_editor single_date "$tip_oid"

    assert_git '2025-01-30T15:02:09+09:00|2025-01-30T01:02:09-05:00|keep this message' \
        show -s --format='%aI|%cI|%B' main
    assert_git "$tip_tree_oid" rev-parse 'main^{tree}'
}

batch_message() {
    local main_oid feature_oid independent_oid root_oid
    commit_file root.txt 'root commit' '2025-01-01T00:00:00+00:00'
    root_oid=$(git rev-parse HEAD)
    commit_file main.txt 'fix: main' '2025-01-02T00:00:00+00:00'
    main_oid=$(git rev-parse HEAD)
    git switch -qc feature "$root_oid"
    commit_file feature.txt 'fix: feature' '2025-01-03T00:00:00+00:00'
    feature_oid=$(git rev-parse HEAD)
    git switch -qc independent "$root_oid"
    commit_file independent.txt 'fix: independent' '2025-01-04T00:00:00+00:00'
    independent_oid=$(git rev-parse HEAD)
    git switch -q main

    run_editor batch_message "$main_oid" "$feature_oid"

    assert_git 'chore: main' show -s --format=%B main
    assert_git 'chore: feature' show -s --format=%B feature
    assert_git "$independent_oid" rev-parse independent
    assert_git "$root_oid" rev-parse 'main^'
    assert_git "$root_oid" rev-parse 'feature^'
}

regex_retry() {
    local tip_oid
    commit_file root.txt 'fix: first' '2025-01-01T00:00:00+00:00'
    commit_file tip.txt 'fix: second' '2025-01-02T00:00:00+00:00'
    tip_oid=$(git rev-parse HEAD)

    run_editor regex_retry "$tip_oid"

    assert_git 'chore: first' show -s --format=%B 'main^'
    assert_git 'chore: second' show -s --format=%B main
}

merge_history() {
    local root_oid main_oid feature_oid original_tree_oid rewritten_feature_oid
    commit_file root.txt 'root commit' '2025-01-01T00:00:00+00:00'
    root_oid=$(git rev-parse HEAD)
    commit_file main.txt 'main commit' '2025-01-02T00:00:00+00:00'
    main_oid=$(git rev-parse HEAD)
    git switch -qc feature "$root_oid"
    commit_file feature.txt 'feature commit' '2025-01-03T00:00:00+00:00'
    feature_oid=$(git rev-parse HEAD)
    git switch -q main
    GIT_AUTHOR_DATE='2025-01-04T00:00:00+00:00' GIT_COMMITTER_DATE='2025-01-04T00:00:00+00:00' \
        git merge -q --no-ff -m 'merge feature' feature
    original_tree_oid=$(git rev-parse 'main^{tree}')

    run_editor single_message "$feature_oid"

    rewritten_feature_oid=$(git rev-parse feature)
    assert_git 'feature commit edited' show -s --format=%B feature
    assert_git "$main_oid $rewritten_feature_oid" show -s --format=%P main
    assert_git 'merge feature' show -s --format=%B main
    assert_git "$original_tree_oid" rev-parse 'main^{tree}'
}

batch_date() {
    commit_file root.txt 'first date' '2025-01-31T09:00:00+09:00' '2025-01-31T01:00:00-05:00'
    commit_file tip.txt 'second date' '2025-01-31T10:00:00+02:00' '2025-01-31T12:00:00-03:00'

    run_editor batch_date

    assert_git '2025-02-28T09:00:00+09:00|2025-02-28T01:00:00-05:00|first date' \
        show -s --format='%aI|%cI|%B' 'main^'
    assert_git '2025-02-28T10:00:00+02:00|2025-02-28T12:00:00-03:00|second date' \
        show -s --format='%aI|%cI|%B' main
}

cancel_rewrite() {
    local tip_oid original_refs original_object_ids actual_object_ids
    commit_file tip.txt 'cancel this edit' '2025-01-01T00:00:00+00:00'
    tip_oid=$(git rev-parse HEAD)
    original_refs=$(git for-each-ref --format='%(refname) %(objectname)')
    original_object_ids=$(git_object_ids)

    run_editor cancel_rewrite "$tip_oid"

    assert_git "$original_refs" for-each-ref --format='%(refname) %(objectname)'
    assert_git refs/heads/main symbolic-ref HEAD
    actual_object_ids=$(git_object_ids)
    assert_equal "$original_object_ids" "$actual_object_ids" 'Git objects after cancellation'
}

ref_conflict() {
    local root_oid main_oid feature_oid
    commit_file root.txt 'shared commit' '2025-01-01T00:00:00+00:00'
    root_oid=$(git rev-parse HEAD)
    commit_file main.txt 'main commit' '2025-01-02T00:00:00+00:00'
    main_oid=$(git rev-parse HEAD)
    git switch -qc feature "$root_oid"
    commit_file feature.txt 'feature commit' '2025-01-03T00:00:00+00:00'
    feature_oid=$(git rev-parse HEAD)
    git switch -q main

    run_editor ref_conflict "$root_oid" "$feature_oid"

    assert_git "$main_oid" rev-parse main
    assert_git "$root_oid" rev-parse feature
    assert_git refs/heads/main symbolic-ref HEAD
}

shallow_history() {
    local boundary_oid tip_oid original_refs original_object_ids actual_object_ids
    commit_file root.txt 'outside shallow history' '2025-01-01T00:00:00+00:00'
    commit_file boundary.txt 'shallow boundary' '2025-01-02T00:00:00+00:00'
    boundary_oid=$(git rev-parse HEAD)
    commit_file tip.txt 'shallow tip' '2025-01-03T00:00:00+00:00'
    git clone -q --depth=2 --no-local "$PWD" '../shallow repository'
    cd '../shallow repository'
    assert_git true rev-parse --is-shallow-repository
    tip_oid=$(git rev-parse main)
    original_refs=$(git for-each-ref --format='%(refname) %(objectname)')
    original_object_ids=$(git_object_ids)

    run_editor shallow_boundary "$boundary_oid"

    assert_git "$original_refs" for-each-ref --format='%(refname) %(objectname)'
    actual_object_ids=$(git_object_ids)
    assert_equal "$original_object_ids" "$actual_object_ids" 'Git objects after rejecting an edit to the shallow boundary'

    run_editor single_message "$tip_oid"

    assert_git 'shallow tip edited' show -s --format=%B main
    assert_git "$boundary_oid" rev-parse 'main^'
    assert_git "$tip_oid" rev-parse origin/main
    assert_equal "$boundary_oid" "$(cat .git/shallow)" 'Shallow boundary after editing the tip'
}
