---
title: "Computadoras cuánticas y Solana: la amenaza y el plan"
description: Qué es una computadora cuántica, por qué importa para cadenas de bloques como Solana y cómo Solana planea proteger los activos y el consenso.
publishedAt: 2027-01-01
updatedAt: 2027-01-01
---

Un pago en Solana es seguro porque nadie puede falsificar una firma. Una firma se
hace con una clave privada, y demuestra que el dueño aprobó el pago. Esa
seguridad depende de matemáticas que una computadora normal no puede resolver.
Una computadora cuántica lo bastante grande podría resolver parte de esas
matemáticas. Esto se llama la amenaza cuántica, y los equipos centrales de Solana
y muchos equipos de su ecosistema trabajan en una respuesta.

Este artículo explica qué es una computadora cuántica, cómo podría afectar a una
cadena de bloques y qué hace Solana al respecto. Está escrito en palabras
sencillas. No necesitas ser criptógrafo para seguirlo.

## ¿Qué es una computadora cuántica?

Una computadora normal guarda información en bits. Cada bit es 0 o 1. Una
computadora cuántica usa **qubits**. Un qubit puede ser 0 y 1 al mismo tiempo, y
muchos qubits pueden trabajar juntos de maneras que los bits normales no pueden.

Eso no hace que una computadora cuántica sea más rápida en todo. Es muy buena en
unas pocas tareas especiales. Una es encontrar los factores de un número grande.
Otra es encontrar un patrón oculto en una gran cantidad de datos. Algunos tipos
de cifrado se basan en que esas tareas son demasiado difíciles para una
computadora normal. Una computadora cuántica grande las haría fáciles.

Hoy no se conoce ninguna máquina así. Las que existen son pequeñas y están llenas
de errores. Los expertos no se ponen de acuerdo sobre cuándo llegará una
realmente peligrosa. La mayoría está de acuerdo en que conviene prepararse antes,
porque cambiar a una criptografía nueva tarda años.

## Por qué importa a las cadenas de bloques

Una cartera cripto no guarda monedas. Guarda claves. Cuando envías dinero, tu
cartera firma la transacción con tu clave privada, y la red comprueba la firma
con tu clave pública. Si alguien puede descubrir tu clave privada a partir de tu
clave pública, puede firmar pagos como si fuera tú.

Solana usa hoy dos sistemas de firma:

- **Ed25519** protege tus activos y cada transacción que envías. Es un sistema de
  firma de curva elíptica.
- **BLS12-381** es una curva elíptica que ayuda a los validadores a ponerse de
  acuerdo sobre el orden de los bloques y a mantener pequeños los mensajes de
  consenso.

Los dos son sistemas de curva elíptica, y los dos son el tipo de matemáticas que
una computadora cuántica grande podría romper. La clave pública se ve en la red,
así que un atacante podría recoger claves públicas ahora e intentar romperlas más
tarde. A veces se llama «recoger ahora, descifrar después».

## ¿Está en riesgo el dinero en Solana hoy?

No. En enero de 2027, los activos en Solana están seguros frente a los ataques
conocidos. No se conoce una computadora cuántica que pueda romper Ed25519 o
BLS12-381. Los planes de abajo preparan un riesgo que puede llegar en el futuro;
no responden a una rotura que ya haya pasado.

Aun así, el trabajo no puede esperar. Carteras, casas de cambio, validadores y
apps necesitan tiempo para cambiar. Los equipos centrales de Solana fijaron
objetivos públicos para que todo el ecosistema avance junto.

## Cómo Solana planea proteger los activos

La meta es que cada dueño pueda proteger su dinero con criptografía poscuántica
antes del **31 de marzo de 2027**. El plan tiene varias partes.

### Claves de recuperación en un nuevo programa nativo

Un nuevo programa nativo permitirá a un usuario registrar **claves de respaldo**
en varios sistemas de firma poscuántica. Si un sistema resulta débil, la red
puede dejar de aceptarlo y pasar a una clave que el usuario todavía tiene. El
usuario no pierde fondos mientras ocurre el cambio.

El programa admitirá estos sistemas poscuánticos del NIST:

- **Falcon-512 (FN-DSA)** — basado en matemáticas de retículos. Firma y clave
  pública pequeñas.
- **Dilithium2 (ML-DSA-44)** — también basado en retículos. Muy estandarizado y
  bien estudiado.
- **SLH-DSA-128s (FIPS 205)** — basado en funciones hash. Clave pública muy
  pequeña y firma grande.

El programa está planeado para el primer trimestre de 2027, con la meta de
protección en la red principal antes del 31 de marzo de 2027.

### Una prueba que funciona después de romper la curva

Casi todas las carteras crean claves a partir de una frase de recuperación. Anza
creó **Ed25519-PoKoS**, una prueba de conocimiento cero que demuestra que posees
una clave Ed25519 sin revelar la clave ni su secreto. Sigue funcionando aunque la
curva esté rota. Así, las carteras con frase de recuperación pueden probar la
propiedad de sus cuentas en un futuro poscuántico. Para las claves importadas sin
frase de recuperación, se publicará más adelante un camino aparte.

### Espacio para firmas más grandes

Las firmas poscuánticas son más grandes que las de hoy. El formato **transaction
v1** de Solana se activó en septiembre de 2026. Subió el tamaño máximo de una
transacción de 1.232 bytes a 4.096 bytes, lo que da espacio a las firmas más
grandes.

### Menos costo para las comprobaciones poscuánticas

Los programas en la cadena que comprueban firmas poscuánticas necesitan más
trabajo de cómputo. **SIMD-0579** añade una llamada al sistema Keccak-p1600 que
reduce a la mitad, más o menos, el costo de esas comprobaciones. Está planeado
para el primer trimestre de 2027.

### Un grupo de trabajo para todo el ecosistema

La Solana Foundation formó el **Solana Post-Quantum Working Group**. Reúne a
equipos centrales, criptógrafos, equipos de carteras, proveedores de
infraestructura e instituciones — nombres como Anza, Firedancer, Phantom,
Solflare, Coinbase, Kraken, Ledger, Trezor, Circle, Chainlink, Mastercard y
Stripe, entre muchos otros. El grupo ayuda a los equipos a entender qué debe
cambiar, a probar el código nuevo y a avanzar al mismo tiempo que los equipos
centrales.

## Cómo Solana planea proteger el consenso

El consenso es cómo los validadores se ponen de acuerdo sobre qué bloques existen
y en qué orden. El consenso actual de Solana, Alpenglow, usa firmas BLS12-381.

Anza está construyendo **Quantumglow**, una actualización que reemplaza esas
firmas de curva elíptica por un sistema basado en hash llamado **Ax**. Pertenece a
la misma familia que el estándar del NIST XMSS. Una firma cabe en un paquete de
red y se comprueba rápido por toda la red. Quantumglow apunta a activarse en la
red principal antes de **finales de 2027**.

## Fechas clave

- **8 de abril de 2026:** Anza publica Ed25519-PoKoS.
- **30 de julio de 2026:** Anza publica Quantumglow.
- **15 de septiembre de 2026:** Transaction v1 se activa, con espacio para firmas
  más grandes.
- **11 de octubre de 2026:** Un clúster de prueba funcionó con firmas poscuánticas
  a 18,5 mil transacciones por segundo.
- **T1 2027:** Programa nativo de claves de respaldo, con la meta de protección
  poscuántica de activos en la red principal antes del 31 de marzo de 2027.
- **T1 2027:** Llamada al sistema SIMD-0579 Keccak-p1600.
- **Finales de 2027:** Meta de Quantumglow en la red principal.

## Qué significa para ti

- **Si tienes cripto:** hoy no hace falta hacer nada. Si tu cartera usa una frase
  de recuperación, todavía puedes probar que tus activos son tuyos aunque se rompa
  la curva. Guarda tu frase de recuperación en un lugar seguro y sin conexión, e
  instala las actualizaciones de la cartera cuando lleguen.
- **Si desarrollas:** planea admitir el registro de claves de respaldo y las
  pruebas Ed25519-PoKoS. Transaction v1 ya permite los datos más grandes que
  necesitan las firmas poscuánticas.
- **Si operas un validador:** Quantumglow reemplaza BLS12-381 por un sistema
  basado en hash, con meta para finales de 2027.
- **Si eres una casa de cambio o custodia:** planea el registro de claves de
  respaldo para las cuentas que administras.

Si quieres entender primero las carteras y las claves, lee
[qué es de verdad una cartera cripto](/es/learn/what-is-a-crypto-wallet) y
[qué ocurre cuando pagas con una cartera](/es/learn/paying-with-a-wallet). Para
aprender sin riesgo, puedes practicar con dinero de prueba gratis en
[modo de prueba](/es/learn/test-money-on-devnet).

## Referencias

- [Solana is going post-quantum](https://solana.com/news/solana-is-going-post-quantum)
- [Announcing Solana's Post-Quantum Working Group](https://solana.com/news/announcing-solanas-post-quantum-working-group)
