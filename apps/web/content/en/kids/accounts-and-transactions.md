---
title: Accounts and transactions
description: A transaction is a signed request that changes accounts.
chapter: 3
order: 1
emoji: 🔄
words:
  - term: Account
    meaning: A place on the network that holds coins or records.
  - term: Transaction
    meaning: A signed request that changes accounts.
questions:
  - id: accounts-and-transactions-q1
    prompt: What is a transaction?
    choices:
      - A list of all wallets
      - A signed request that changes accounts on the network
      - A kind of password
  - id: accounts-and-transactions-q2
    prompt: Who signs a transaction?
    choices:
      - The wallet's owner
      - Any validator
      - The shop
  - id: accounts-and-transactions-q3
    prompt: What happens when a transaction is confirmed?
    choices:
      - It disappears
      - It becomes a private note
      - The network writes it into a block
---

On Solana, an **account** is a place that holds coins or records. A **transaction** is a request to change accounts, for example to move test SOL from one wallet to another.

Only the wallet's owner can sign the transaction. When the network confirms it, the transaction is written into a block and cannot be changed.
