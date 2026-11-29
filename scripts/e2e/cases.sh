# Git fixtures and assertions for each terminal scenario.

commit() {
    local file=$1 message=$2 author_date=$3 committer_date=${4:-$3}
    printf '%s\n' "$message" > "$file"
    git add -- "$file"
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

run_editor() {
    local scenario=$1
    shift
    expect "$script_dir/drive_editor.exp" "$binary" "$PWD" ../terminal.log "$scenario" "$@"
}

single_message() {
    local root_oid root_tree root_identities tip_tree
    commit root.txt 'root commit' '2025-01-01T01:00:00+01:00' '2024-12-31T19:00:00-05:00'
    root_oid=$(git rev-parse HEAD)
    root_tree=$(git rev-parse 'HEAD^{tree}')
    root_identities=$(git show -s --format='%an|%ae|%aI|%cn|%ce|%cI' HEAD)
    commit tip.txt 'tip commit' '2025-01-02T00:00:00+00:00'
    tip_tree=$(git rev-parse 'HEAD^{tree}')

    run_editor single_message "$root_oid"

    assert_git 'root commit edited' show -s --format=%B 'main^'
    assert_git 'tip commit' show -s --format=%B main
    assert_git "$root_identities" show -s --format='%an|%ae|%aI|%cn|%ce|%cI' 'main^'
    assert_git "$root_tree" rev-parse 'main^^{tree}'
    assert_git "$tip_tree" rev-parse 'main^{tree}'
}

batch_message() {
    local main_oid feature_oid independent_oid root_oid
    commit root.txt 'root commit' '2025-01-01T00:00:00+00:00'
    root_oid=$(git rev-parse HEAD)
    commit main.txt 'fix: main' '2025-01-02T00:00:00+00:00'
    main_oid=$(git rev-parse HEAD)
    git switch -qc feature "$root_oid"
    commit feature.txt 'fix: feature' '2025-01-03T00:00:00+00:00'
    feature_oid=$(git rev-parse HEAD)
    git switch -qc independent "$root_oid"
    commit independent.txt 'fix: independent' '2025-01-04T00:00:00+00:00'
    independent_oid=$(git rev-parse HEAD)
    git switch -q main

    run_editor batch_message "$main_oid" "$feature_oid"

    assert_git 'chore: main' show -s --format=%B main
    assert_git 'chore: feature' show -s --format=%B feature
    assert_git "$independent_oid" rev-parse independent
    assert_git "$root_oid" rev-parse 'main^'
    assert_git "$root_oid" rev-parse 'feature^'
}

merge_history() {
    local root_oid main_oid feature_oid original_tree rewritten_feature
    commit root.txt 'root commit' '2025-01-01T00:00:00+00:00'
    root_oid=$(git rev-parse HEAD)
    commit main.txt 'main commit' '2025-01-02T00:00:00+00:00'
    main_oid=$(git rev-parse HEAD)
    git switch -qc feature "$root_oid"
    commit feature.txt 'feature commit' '2025-01-03T00:00:00+00:00'
    feature_oid=$(git rev-parse HEAD)
    git switch -q main
    GIT_AUTHOR_DATE='2025-01-04T00:00:00+00:00' GIT_COMMITTER_DATE='2025-01-04T00:00:00+00:00' \
        git merge -q --no-ff -m 'merge feature' feature
    original_tree=$(git rev-parse 'main^{tree}')

    run_editor single_message "$feature_oid"

    rewritten_feature=$(git rev-parse feature)
    assert_git 'feature commit edited' show -s --format=%B feature
    assert_git "$main_oid $rewritten_feature" show -s --format=%P main
    assert_git 'merge feature' show -s --format=%B main
    assert_git "$original_tree" rev-parse 'main^{tree}'
}

batch_date() {
    commit root.txt 'first date' '2025-01-31T09:00:00+09:00' '2025-01-31T01:00:00-05:00'
    commit tip.txt 'second date' '2025-01-31T10:00:00+02:00' '2025-01-31T12:00:00-03:00'

    run_editor batch_date

    assert_git '2025-02-28T09:00:00+09:00|2025-02-28T01:00:00-05:00|first date' \
        show -s --format='%aI|%cI|%B' 'main^'
    assert_git '2025-02-28T10:00:00+02:00|2025-02-28T12:00:00-03:00|second date' \
        show -s --format='%aI|%cI|%B' main
}

cancel_rewrite() {
    local tip_oid refs objects actual_objects
    commit tip.txt 'cancel this edit' '2025-01-01T00:00:00+00:00'
    tip_oid=$(git rev-parse HEAD)
    refs=$(git for-each-ref --format='%(refname) %(objectname)')
    objects=$(git cat-file --batch-all-objects --batch-check='%(objectname)' | LC_ALL=C sort)

    run_editor cancel_rewrite "$tip_oid"

    assert_git "$refs" for-each-ref --format='%(refname) %(objectname)'
    assert_git refs/heads/main symbolic-ref HEAD
    actual_objects=$(git cat-file --batch-all-objects --batch-check='%(objectname)' | LC_ALL=C sort)
    assert_equal "$objects" "$actual_objects" 'Git objects after cancellation'
}

ref_conflict() {
    local root_oid main_oid feature_oid
    commit root.txt 'shared commit' '2025-01-01T00:00:00+00:00'
    root_oid=$(git rev-parse HEAD)
    commit main.txt 'main commit' '2025-01-02T00:00:00+00:00'
    main_oid=$(git rev-parse HEAD)
    git switch -qc feature "$root_oid"
    commit feature.txt 'feature commit' '2025-01-03T00:00:00+00:00'
    feature_oid=$(git rev-parse HEAD)
    git switch -q main

    run_editor ref_conflict "$root_oid" "$feature_oid"

    assert_git "$main_oid" rev-parse main
    assert_git "$root_oid" rev-parse feature
    assert_git refs/heads/main symbolic-ref HEAD
}
