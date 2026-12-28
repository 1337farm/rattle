#!/usr/bin/env node
// Copyright (c) 2026 Daniel White (1337farm)
// SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
// Layered on top of base Rattle (does not apply to preexisting base Rattle code).
// Canonical licensing hub: https://github.com/1337farm/licensing
//
// Pure GitHub GraphQL API helper for 1337farm/rattle (zero-dependency Node.js port of gh_ledger.py).
// Zero git, zero gh CLI, zero subprocess calls.
// Reads GITHUB_TOKEN from the environment only; never writes secrets to disk.

import fs from "node:fs";

const OWNER = "1337farm";
const NAME = "rattle";
const GRAPHQL_URL = "https://api.github.com/graphql";
const UA = "Mozilla/5.0 (compatible; Google-Agent; +https://developers.google.com/crawling/docs/crawlers-fetchers/google-agent)";

async function gql(query, variables = null) {
  const token = (process.env.GITHUB_TOKEN || "").trim();
  if (!token) {
    throw new Error("GITHUB_TOKEN environment variable is required for GitHub GraphQL API.");
  }
  const payload = variables ? { query, variables } : { query };
  const resp = await fetch(GRAPHQL_URL, {
    method: "POST",
    headers: {
      "User-Agent": UA,
      Accept: "application/vnd.github+json",
      Authorization: `Bearer ${token}`,
      "Content-Type": "application/json",
    },
    body: JSON.stringify(payload),
    signal: AbortSignal.timeout(25000),
  });
  const text = await resp.text();
  if (!resp.ok) {
    const msg = text.slice(0, 300).replaceAll(token, "[REDACTED]");
    throw new Error(`GraphQL HTTP ${resp.status}: ${msg}`);
  }
  const body = JSON.parse(text);
  if (body.errors) {
    const errTxt = JSON.stringify(body.errors).slice(0, 400).replaceAll(token, "[REDACTED]");
    throw new Error(`GraphQL errors: ${errTxt}`);
  }
  return body.data;
}

async function getBranchOid(branch) {
  const data = await gql(
    `query($owner: String!, $name: String!, $ref: String!) {
      repository(owner: $owner, name: $name) {
        ref(qualifiedName: $ref) { target { oid } }
      }
    }`,
    { owner: OWNER, name: NAME, ref: `refs/heads/${branch}` }
  );
  const ref = data.repository?.ref;
  if (!ref) throw new Error(`Branch not found: ${branch}`);
  return ref.target.oid;
}

async function getIssueId(number) {
  const data = await gql(
    `query($owner: String!, $name: String!, $num: Int!) {
      repository(owner: $owner, name: $name) {
        issue(number: $num) { id url }
      }
    }`,
    { owner: OWNER, name: NAME, num: number }
  );
  const issue = data.repository?.issue;
  if (!issue) throw new Error(`Issue #${number} not found.`);
  return { id: issue.id, url: issue.url };
}

async function cmdStatus(args) {
  let branch = "feat/wasm-target";
  for (let i = 0; i < args.length; i++) {
    if (args[i] === "--branch" && args[i + 1]) branch = args[++i];
  }
  const data = await gql(
    `query($owner: String!, $name: String!, $ref: String!) {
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
          nodes { number title comments { totalCount } }
        }
      }
    }`,
    { owner: OWNER, name: NAME, ref: `refs/heads/${branch}` }
  );
  const repo = data.repository;
  const t = repo.ref.target;
  console.log(`${branch} HEAD: ${t.oid.slice(0, 9)} | ${t.committedDate} | ${t.messageHeadline}`);
  if (t.statusCheckRollup) {
    console.log(`Checks state: ${t.statusCheckRollup.state}`);
    for (const n of t.statusCheckRollup.contexts.nodes) {
      if (n.__typename === "CheckRun") {
        console.log(`  - ${n.name} | ${n.status} | ${n.conclusion}`);
      }
    }
  }
  console.log("\nOpen Issues:");
  for (const i of repo.issues.nodes) {
    console.log(`  #${i.number} | ${i.title} (comments=${i.comments.totalCount})`);
  }
}

async function cmdComment(args) {
  if (args.length < 2) throw new Error("Usage: gh_ledger.mjs comment <issue> <body>");
  const issueNum = Number(args[0]);
  const body = args[1];
  const { id } = await getIssueId(issueNum);
  const data = await gql(
    `mutation($input: AddCommentInput!) {
      addComment(input: $input) { commentEdge { node { url } } }
    }`,
    { input: { subjectId: id, body } }
  );
  console.log(`Posted comment: ${data.addComment.commentEdge.node.url}`);
}

async function cmdUpdateIssue(args) {
  if (args.length < 2) throw new Error("Usage: gh_ledger.mjs update-issue <issue> <body>");
  const issueNum = Number(args[0]);
  const body = args[1];
  const { id } = await getIssueId(issueNum);
  const data = await gql(
    `mutation($input: UpdateIssueInput!) {
      updateIssue(input: $input) { issue { number url } }
    }`,
    { input: { id, body } }
  );
  const iss = data.updateIssue.issue;
  console.log(`Updated issue #${iss.number}: ${iss.url}`);
}

async function cmdCommit(args) {
  let expectedOid = "";
  const positional = [];
  for (let i = 0; i < args.length; i++) {
    if (args[i] === "--expected-oid" && args[i + 1]) expectedOid = args[++i];
    else positional.push(args[i]);
  }
  if (positional.length < 3) {
    throw new Error("Usage: gh_ledger.mjs commit <branch> <message> <files...> [--expected-oid <oid>]");
  }
  const [branch, message, ...files] = positional;
  const headOid = expectedOid || (await getBranchOid(branch));
  const additions = files.map((relPath) => {
    const norm = relPath.replace(/^\.\//, "");
    return { path: norm, contents: fs.readFileSync(norm).toString("base64") };
  });
  const data = await gql(
    `mutation($input: CreateCommitOnBranchInput!) {
      createCommitOnBranch(input: $input) { commit { oid url messageHeadline } }
    }`,
    {
      input: {
        branch: { repositoryNameWithOwner: `${OWNER}/${NAME}`, branchName: branch },
        message: { headline: message },
        fileChanges: { additions },
        expectedHeadOid: headOid,
      },
    }
  );
  const c = data.createCommitOnBranch.commit;
  console.log(`Committed ${c.oid.slice(0, 9)} | ${c.messageHeadline} | ${c.url}`);
}

async function main() {
  const [cmd, ...rest] = process.argv.slice(2);
  if (cmd === "status") await cmdStatus(rest);
  else if (cmd === "comment") await cmdComment(rest);
  else if (cmd === "update-issue") await cmdUpdateIssue(rest);
  else if (cmd === "commit") await cmdCommit(rest);
  else {
    console.error("Usage: gh_ledger.mjs <status|comment|update-issue|commit> [...]");
    process.exit(1);
  }
}

main().catch((err) => {
  console.error(`ERROR: ${err.message}`);
  process.exit(1);
});
