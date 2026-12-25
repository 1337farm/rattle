#!/usr/bin/env python3
# Copyright (c) 2026 Daniel White (1337farm)
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Layered on top of base Rattle (does not apply to preexisting base Rattle code).
# Canonical licensing hub: https://github.com/1337farm/licensing
#
# Pure GitHub GraphQL API helper for 1337farm/rattle.
# Zero git, zero gh CLI, zero subprocess calls.
# Reads GITHUB_TOKEN from the environment only; never writes secrets to disk.

import argparse
import base64
import json
import os
import sys
import urllib.error
import urllib.request

OWNER = "1337farm"
NAME = "rattle"
GRAPHQL_URL = "https://api.github.com/graphql"
UA = "Mozilla/5.0 (compatible; Google-Agent; +https://developers.google.com/crawling/docs/crawlers-fetchers/google-agent)"


def gql(query, variables=None):
    token = os.environ.get("GITHUB_TOKEN", "").strip()
    if not token:
        raise RuntimeError("GITHUB_TOKEN environment variable is required for GitHub GraphQL API.")
    payload = {"query": query}
    if variables:
        payload["variables"] = variables
    req = urllib.request.Request(
        GRAPHQL_URL,
        data=json.dumps(payload).encode("utf-8"),
        method="POST",
        headers={
            "User-Agent": UA,
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "Content-Type": "application/json",
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=25) as resp:
            body = json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        msg = e.read().decode("utf-8", errors="replace")[:300]
        if token:
            msg = msg.replace(token, "[REDACTED]")
        raise RuntimeError(f"GraphQL HTTP {e.code}: {msg}") from None

    if body.get("errors"):
        err_txt = json.dumps(body["errors"])[:400].replace(token, "[REDACTED]")
        raise RuntimeError(f"GraphQL errors: {err_txt}")
    return body["data"]


def get_branch_oid(branch):
    data = gql(
        """
        query($owner: String!, $name: String!, $ref: String!) {
          repository(owner: $owner, name: $name) {
            ref(qualifiedName: $ref) {
              target { oid }
            }
          }
        }
        """,
        {"owner": OWNER, "name": NAME, "ref": f"refs/heads/{branch}"},
    )
    ref = data["repository"]["ref"]
    if not ref:
        raise RuntimeError(f"Branch not found: {branch}")
    return ref["target"]["oid"]


def get_issue_id(number):
    data = gql(
        """
        query($owner: String!, $name: String!, $num: Int!) {
          repository(owner: $owner, name: $name) {
            issue(number: $num) { id url }
          }
        }
        """,
        {"owner": OWNER, "name": NAME, "num": number},
    )
    issue = data["repository"]["issue"]
    if not issue:
        raise RuntimeError(f"Issue #{number} not found.")
    return issue["id"], issue["url"]


def cmd_status(args):
    data = gql(
        """
        query($owner: String!, $name: String!, $ref: String!) {
          repository(owner: $owner, name: $name) {
            ref(qualifiedName: $ref) {
              target {
                ... on Commit {
                  oid
                  messageHeadline
                  committedDate
                  statusCheckRollup {
                    state
                    contexts(first: 10) {
                      nodes {
                        __typename
                        ... on CheckRun { name status conclusion }
                      }
                    }
                  }
                }
              }
            }
            issues(states: OPEN, first: 10) {
              nodes {
                number
                title
                comments { totalCount }
              }
            }
          }
        }
        """,
        {"owner": OWNER, "name": NAME, "ref": f"refs/heads/{args.branch}"},
    )
    repo = data["repository"]
    t = repo["ref"]["target"]
    print(f"{args.branch} HEAD: {t['oid'][:9]} | {t['committedDate']} | {t['messageHeadline']}")
    rollup = t.get("statusCheckRollup")
    if rollup:
        print(f"Checks state: {rollup['state']}")
        for n in rollup["contexts"]["nodes"]:
            if n.get("__typename") == "CheckRun":
                print(f"  - {n['name']} | {n['status']} | {n['conclusion']}")
    print("\nOpen Issues:")
    for i in repo["issues"]["nodes"]:
        print(f"  #{i['number']} | {i['title']} (comments={i['comments']['totalCount']})")


def cmd_comment(args):
    subject_id, _ = get_issue_id(args.issue)
    data = gql(
        """
        mutation($input: AddCommentInput!) {
          addComment(input: $input) {
            commentEdge { node { url } }
          }
        }
        """,
        {"input": {"subjectId": subject_id, "body": args.body}},
    )
    print(f"Posted comment: {data['addComment']['commentEdge']['node']['url']}")


def cmd_update_issue(args):
    issue_id, _ = get_issue_id(args.issue)
    data = gql(
        """
        mutation($input: UpdateIssueInput!) {
          updateIssue(input: $input) {
            issue { number url }
          }
        }
        """,
        {"input": {"id": issue_id, "body": args.body}},
    )
    iss = data["updateIssue"]["issue"]
    print(f"Updated issue #{iss['number']}: {iss['url']}")


def _encode_file_addition(rel_path):
    norm = rel_path.lstrip("./")
    with open(norm, "rb") as f:
        b64 = base64.b64encode(f.read()).decode("ascii")
    return {"path": norm, "contents": b64}


def cmd_commit(args):
    head_oid = args.expected_oid or get_branch_oid(args.branch)
    additions = list(map(_encode_file_addition, args.files))
    data = gql(
        """
        mutation($input: CreateCommitOnBranchInput!) {
          createCommitOnBranch(input: $input) {
            commit { oid url messageHeadline }
          }
        }
        """,
        {
            "input": {
                "branch": {
                    "repositoryNameWithOwner": f"{OWNER}/{NAME}",
                    "branchName": args.branch,
                },
                "message": {"headline": args.message},
                "fileChanges": {"additions": additions},
                "expectedHeadOid": head_oid,
            }
        },
    )
    c = data["createCommitOnBranch"]["commit"]
    print(f"Committed {c['oid'][:9]} | {c['messageHeadline']} | {c['url']}")


def main():
    p = argparse.ArgumentParser(description="Pure GraphQL helper for 1337farm/rattle")
    sub = p.add_subparsers(dest="cmd", required=True)

    ps = sub.add_parser("status", help="Show branch HEAD, check runs, and open issues via GraphQL")
    ps.add_argument("--branch", default="feat/wasm-target")
    ps.set_defaults(func=cmd_status)

    pc = sub.add_parser("comment", help="Add a comment to an issue via GraphQL")
    pc.add_argument("issue", type=int)
    pc.add_argument("body", type=str)
    pc.set_defaults(func=cmd_comment)

    pu = sub.add_parser("update-issue", help="Update an issue body via GraphQL")
    pu.add_argument("issue", type=int)
    pu.add_argument("body", type=str)
    pu.set_defaults(func=cmd_update_issue)

    pcm = sub.add_parser("commit", help="Create a server-side commit via GraphQL createCommitOnBranch")
    pcm.add_argument("branch", type=str)
    pcm.add_argument("message", type=str)
    pcm.add_argument("files", nargs="+")
    pcm.add_argument("--expected-oid", default="")
    pcm.set_defaults(func=cmd_commit)

    args = p.parse_args()
    args.func(args)


if __name__ == "__main__":
    try:
        main()
    except RuntimeError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        sys.exit(1)
