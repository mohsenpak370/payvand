---
title: "Quantum computers and Solana: the threat and the plan"
description: What quantum computers are, why they matter for blockchains like Solana, and how Solana plans to protect assets and consensus.
publishedAt: 2027-01-01
updatedAt: 2027-01-01
---

A payment on Solana is safe because nobody can fake a signature. A signature is
made with a private key, and it proves that the owner approved the payment. That
security rests on math that normal computers cannot solve. A large enough
quantum computer could solve some of that math. This is called the quantum
threat, and Solana's core developers and many teams in its ecosystem are working
on an answer.

This post explains what a quantum computer is, how it could affect a blockchain,
and what Solana is doing about it. It is written in plain words. You do not need
to be a cryptographer to follow it.

## What is a quantum computer?

A normal computer stores information in bits. Each bit is either 0 or 1. A
quantum computer uses **qubits**. A qubit can be 0 and 1 at the same time, and
many qubits can work together in ways normal bits cannot.

That does not make a quantum computer faster at everything. It is very good at a
few special jobs. One of them is finding the factors of a large number. Another
is finding a hidden pattern in a large amount of data. Some kinds of encryption
are built on the idea that these jobs are too hard for a normal computer. A
large quantum computer would make them easy.

No such machine is known to exist today. The machines that exist now are small
and full of errors. Experts disagree about when a truly dangerous one will
arrive. Most agree that it is wise to prepare before it does, because a move to
new cryptography takes years.

## Why blockchains care

A crypto wallet does not hold coins. It holds keys. When you send money, your
wallet signs the transaction with your private key, and the network checks the
signature with your public key. If someone can work out your private key from
your public key, they can sign payments as if they were you.

Solana uses two signature systems today:

- **Ed25519** protects your assets and every transaction you send. It is an
  elliptic-curve signature scheme.
- **BLS12-381** is an elliptic curve that helps validators agree on the order of
  blocks and keep consensus messages small.

Both are elliptic-curve systems, and both are the kind of math a large quantum
computer could break. The public key is visible on the network, so an attacker
could collect public keys now and try to break them later. This is sometimes
called "harvest now, decrypt later".

## Is the money on Solana at risk today?

No. As of January 2027, assets on Solana are safe against known attacks. No
quantum computer that can break Ed25519 or BLS12-381 is known. The plans below
are preparation for a risk that may arrive in the future, not a response to a
break that has already happened.

Still, the work cannot wait. Wallets, exchanges, validators and apps all need
time to change. Solana's core developers have set public targets so the whole
ecosystem can move together.

## How Solana plans to protect assets

The goal is for every holder to be able to secure their money with
post-quantum cryptography by **March 31, 2027**. Solana's plan has several parts.

### Recovery keys in a new native program

A new native program will let a user register **backup keys** under several
post-quantum signature schemes. If one scheme turns out to be weak, the network
can stop accepting it and move to a key the user still holds. The user does not
lose funds while the change happens.

The program will support these NIST post-quantum schemes:

- **Falcon-512 (FN-DSA)** — based on lattice math. A small signature and a small
  public key.
- **Dilithium2 (ML-DSA-44)** — also based on lattice math. Widely standardized
  and well studied.
- **SLH-DSA-128s (FIPS 205)** — based on hash functions. A very small public key
  and a large signature.

The program is planned for the first quarter of 2027, with the target of
protection on mainnet by March 31, 2027.

### A proof that works after a curve break

Most wallets create keys from a seed phrase. Anza built **Ed25519-PoKoS**, a
zero-knowledge proof that shows you own an Ed25519 key without revealing the key
or its secret. It still works even if the curve is broken. That means seed-based
wallets can prove ownership of their accounts in a post-quantum future. For keys
that were imported without a seed phrase, a separate path will be published
later.

### Room for bigger signatures

Post-quantum signatures are larger than today's signatures. Solana's
**transaction v1** format went live in September 2026. It raised the maximum
transaction size from 1,232 bytes to 4,096 bytes, which gives the larger
signatures room to fit.

### Lower cost for post-quantum checks

On-chain programs that check post-quantum signatures need more computer work.
**SIMD-0579** adds a Keccak-p1600 system call that cuts the cost of these checks
by about half. It is planned for the first quarter of 2027.

### A working group for the whole ecosystem

The Solana Foundation formed the **Solana Post-Quantum Working Group**. It brings
together core developers, cryptographers, wallet teams, infrastructure providers
and institutions — names such as Anza, Firedancer, Phantom, Solflare, Coinbase,
Kraken, Ledger, Trezor, Circle, Chainlink, Mastercard and Stripe, among many
others. The group helps teams understand what must change, test new code, and
move at the same time as the core developers.

## How Solana plans to protect consensus

Consensus is how validators agree which blocks exist and in what order. Solana's
current consensus, Alpenglow, uses BLS12-381 signatures.

Anza is building **Quantumglow**, an upgrade that replaces those elliptic-curve
signatures with a hash-based scheme called **Ax**. It belongs to the same family
as the NIST-standard XMSS. A signature fits in one network packet and can be
checked quickly across the network. Quantumglow is targeted for mainnet
activation by the **end of 2027**.

## Key dates

- **April 8, 2026:** Anza published Ed25519-PoKoS.
- **July 30, 2026:** Anza published Quantumglow.
- **September 15, 2026:** Transaction v1 went live, with room for larger
  signatures.
- **October 11, 2026:** A test cluster ran with post-quantum signatures at
  18.5k transactions per second.
- **Q1 2027:** Recovery-key native program, with the target of post-quantum
  asset protection on mainnet by March 31, 2027.
- **Q1 2027:** SIMD-0579 Keccak-p1600 system call.
- **End of 2027:** Target for Quantumglow on mainnet.

## What this means for you

- **If you hold crypto:** no action is needed today. If your wallet uses a seed
  phrase, you can still prove ownership of your assets even after a curve break.
  Keep your recovery phrase safe and offline, and install wallet updates when
  they arrive.
- **If you are a developer:** plan to support backup-key registration and
  Ed25519-PoKoS proofs. Transaction v1 already allows the larger payloads that
  post-quantum signatures need.
- **If you run a validator:** Quantumglow replaces BLS12-381 with a hash-based
  scheme, targeted for the end of 2027.
- **If you are an exchange or custodian:** plan backup-key registration for the
  accounts you manage.

If you want to understand wallets and keys first, read
[what a crypto wallet is](/learn/what-is-a-crypto-wallet) and
[what happens when you pay with a wallet](/learn/paying-with-a-wallet). To learn
with no risk, you can practise with free test money in
[test mode](/learn/test-money-on-devnet).

## References

- [Solana is going post-quantum](https://solana.com/news/solana-is-going-post-quantum)
- [Announcing Solana's Post-Quantum Working Group](https://solana.com/news/announcing-solanas-post-quantum-working-group)
