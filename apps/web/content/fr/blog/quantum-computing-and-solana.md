---
title: "Ordinateurs quantiques et Solana : la menace et le plan"
description: Ce qu'est un ordinateur quantique, pourquoi il compte pour les blockchains comme Solana et comment Solana veut protéger les actifs et le consensus.
publishedAt: 2027-01-01
updatedAt: 2027-01-01
---

Un paiement sur Solana est sûr parce que personne ne peut imiter une signature. Une
signature est faite avec une clé privée, et elle prouve que le propriétaire a
approuvé le paiement. Cette sécurité repose sur des mathématiques qu'un ordinateur
normal ne peut pas résoudre. Un ordinateur quantique assez grand pourrait en
résoudre une partie. C'est ce qu'on appelle la menace quantique, et les équipes
de base de Solana ainsi que de nombreuses équipes de son écosystème travaillent
sur une réponse.

Cet article explique ce qu'est un ordinateur quantique, comment il pourrait
toucher une blockchain et ce que Solana fait contre cela. Il est écrit en mots
simples. Vous n'avez pas besoin d'être cryptographe pour le suivre.

## Qu'est-ce qu'un ordinateur quantique ?

Un ordinateur normal stocke l'information en bits. Chaque bit vaut 0 ou 1. Un
ordinateur quantique utilise des **qubits**. Un qubit peut valoir 0 et 1 en même
temps, et beaucoup de qubits peuvent travailler ensemble d'une manière impossible
aux bits normaux.

Cela ne rend pas un ordinateur quantique plus rapide pour tout. Il est très bon
à quelques tâches spéciales. L'une d'elles est de trouver les facteurs d'un grand
nombre. Une autre est de trouver un motif caché dans une grande quantité de
données. Certains chiffrements reposent sur l'idée que ces tâches sont trop
difficiles pour un ordinateur normal. Un grand ordinateur quantique les rendrait
faciles.

On ne connaît aucune telle machine aujourd'hui. Les machines qui existent sont
petites et pleines d'erreurs. Les experts ne sont pas d'accord sur le moment où
une machine vraiment dangereuse arrivera. La plupart conviennent qu'il est sage
de se préparer avant, car passer à une nouvelle cryptographie prend des années.

## Pourquoi les blockchains s'en soucient

Un portefeuille crypto ne détient pas de pièces. Il détient des clés. Quand vous
envoyez de l'argent, votre portefeuille signe la transaction avec votre clé
privée, et le réseau vérifie la signature avec votre clé publique. Si quelqu'un
peut retrouver votre clé privée à partir de votre clé publique, il peut signer
des paiements comme s'il était vous.

Solana utilise aujourd'hui deux systèmes de signature :

- **Ed25519** protège vos actifs et chaque transaction que vous envoyez. C'est un
  système à courbe elliptique.
- **BLS12-381** est une courbe elliptique qui aide les validateurs à s'accorder
  sur l'ordre des blocs et à garder les messages de consensus petits.

Les deux reposent sur des courbes elliptiques, et les deux sont le genre de
mathématiques qu'un grand ordinateur quantique pourrait casser. La clé publique
est visible sur le réseau, donc un attaquant pourrait collecter des clés
publiques aujourd'hui et essayer de les casser plus tard. On appelle parfois cela
« récolter maintenant, déchiffrer plus tard ».

## L'argent sur Solana est-il en danger aujourd'hui ?

Non. En janvier 2027, les actifs sur Solana sont sûrs face aux attaques connues.
Aucun ordinateur quantique capable de casser Ed25519 ou BLS12-381 n'est connu.
Les plans ci-dessous préparent un risque qui peut arriver plus tard ; ils ne
répondent pas à une casse déjà survenue.

Pourtant, le travail ne peut pas attendre. Portefeuilles, bourses, validateurs et
applications ont besoin de temps pour changer. Les équipes de base de Solana ont
fixé des objectifs publics pour que tout l'écosystème avance ensemble.

## Comment Solana veut protéger les actifs

Le but est que chaque détenteur puisse sécuriser son argent avec une
cryptographie post-quantique d'ici le **31 mars 2027**. Le plan a plusieurs
parties.

### Des clés de secours dans un nouveau programme natif

Un nouveau programme natif permettra à un utilisateur d'enregistrer des **clés de
secours** selon plusieurs systèmes de signature post-quantique. Si un système
s'avère faible, le réseau peut arrêter de l'accepter et passer à une clé que
l'utilisateur détient encore. L'utilisateur ne perd pas ses fonds pendant ce
changement.

Le programme soutiendra ces systèmes post-quantiques du NIST :

- **Falcon-512 (FN-DSA)** — basé sur les réseaux (lattice). Signature et clé
  publique petites.
- **Dilithium2 (ML-DSA-44)** — aussi basé sur les réseaux (lattice). Très
  standardisé et bien étudié.
- **SLH-DSA-128s (FIPS 205)** — basé sur les fonctions de hachage. Clé publique
  très petite et signature grande.

Le programme est prévu pour le premier trimestre 2027, avec pour but une
protection sur le réseau principal d'ici le 31 mars 2027.

### Une preuve qui marche après la casse d'une courbe

La plupart des portefeuilles créent des clés à partir d'une phrase de
récupération. Anza a créé **Ed25519-PoKoS**, une preuve à connaissance nulle qui
montre que vous possédez une clé Ed25519 sans révéler la clé ni son secret. Elle
marche encore même si la courbe est cassée. Ainsi, les portefeuilles à phrase de
récupération peuvent prouver la propriété de leurs comptes dans un avenir
post-quantique. Pour les clés importées sans phrase de récupération, un chemin
séparé sera publié plus tard.

### De la place pour des signatures plus grandes

Les signatures post-quantiques sont plus grandes que celles d'aujourd'hui. Le
format **transaction v1** de Solana est en ligne depuis septembre 2026. Il a
augmenté la taille maximale d'une transaction de 1 232 octets à 4 096 octets, ce
qui laisse la place aux signatures plus grandes.

### Un coût plus bas pour les vérifications post-quantiques

Les programmes sur la chaîne qui vérifient des signatures post-quantiques
demandent plus de calcul. **SIMD-0579** ajoute un appel système Keccak-p1600 qui
divise à peu près par deux le coût de ces vérifications. Il est prévu pour le
premier trimestre 2027.

### Un groupe de travail pour tout l'écosystème

La Solana Foundation a formé la **Solana Post-Quantum Working Group**. Elle réunit
les équipes de base, des cryptographes, des équipes de portefeuilles, des
fournisseurs d'infrastructure et des institutions — des noms comme Anza,
Firedancer, Phantom, Solflare, Coinbase, Kraken, Ledger, Trezor, Circle, Chainlink,
Mastercard et Stripe, entre beaucoup d'autres. Le groupe aide les équipes à
comprendre ce qui doit changer, à tester le nouveau code et à avancer en même
temps que les équipes de base.

## Comment Solana veut protéger le consensus

Le consensus est la manière dont les validateurs s'accordent sur les blocs qui
existent et leur ordre. Le consensus actuel de Solana, Alpenglow, utilise des
signatures BLS12-381.

Anza construit **Quantumglow**, une mise à niveau qui remplace ces signatures à
courbe elliptique par un système basé sur le hachage appelé **Ax**. Il appartient
à la même famille que le standard NIST XMSS. Une signature tient dans un paquet
réseau et se vérifie vite sur tout le réseau. Quantumglow vise une activation sur
le réseau principal d'ici **fin 2027**.

## Dates clés

- **8 avril 2026 :** Anza publie Ed25519-PoKoS.
- **30 juillet 2026 :** Anza publie Quantumglow.
- **15 septembre 2026 :** Transaction v1 est en ligne, avec la place pour des
  signatures plus grandes.
- **11 octobre 2026 :** Un cluster de test a tourné avec des signatures
  post-quantiques à 18,5 k transactions par seconde.
- **T1 2027 :** Programme natif de clés de secours, avec pour but la protection
  des actifs par cryptographie post-quantique sur le réseau principal d'ici le
  31 mars 2027.
- **T1 2027 :** Appel système SIMD-0579 Keccak-p1600.
- **Fin 2027 :** But de Quantumglow sur le réseau principal.

## Ce que cela signifie pour vous

- **Si vous détenez des cryptos :** aucune action n'est nécessaire aujourd'hui.
  Si votre portefeuille utilise une phrase de récupération, vous pouvez encore
  prouver la propriété de vos actifs même après la casse d'une courbe. Gardez
  votre phrase de récupération en sécurité et hors ligne, et installez les mises
  à jour du portefeuille quand elles arrivent.
- **Si vous développez :** prévoyez la prise en charge de l'enregistrement de
  clés de secours et des preuves Ed25519-PoKoS. Transaction v1 permet déjà les
  charges utiles plus grandes dont les signatures post-quantiques ont besoin.
- **Si vous exploitez un validateur :** Quantumglow remplace BLS12-381 par un
  système basé sur le hachage, visé pour fin 2027.
- **Si vous êtes une bourse ou un dépositaire :** prévoyez l'enregistrement de
  clés de secours pour les comptes que vous gérez.

Si vous voulez d'abord comprendre les portefeuilles et les clés, lisez
[ce qu'est vraiment un portefeuille crypto](/fr/learn/what-is-a-crypto-wallet) et
[ce qui se passe quand vous payez avec un portefeuille](/fr/learn/paying-with-a-wallet).
Pour apprendre sans risque, vous pouvez vous exercer avec de la monnaie de test
gratuite en [mode test](/fr/learn/test-money-on-devnet).

## Références

- [Solana is going post-quantum](https://solana.com/news/solana-is-going-post-quantum)
- [Announcing Solana's Post-Quantum Working Group](https://solana.com/news/announcing-solanas-post-quantum-working-group)
