# Signed file

`approval-signature.pdf` is `test/fixtures/example1.xml` rendered by Lpdf
and signed with a test certificate, which the stamp tests stamp: the bytes
the signature covers must come out of a stamp as they went in.

It holds one approval signature, `adbe.pkcs7.detached` over SHA-256, in an
invisible field named `Signature`, which covers the whole file but its own
value. It was made with OpenSSL 4.1 and
[pyHanko](https://github.com/MatthiasValvekens/pyHanko) 0.32:

```sh
lpdf convert --input test/fixtures/example1.xml --output unsigned.pdf
openssl req -x509 -newkey rsa:2048 -nodes -days 36500 \
    -subj "/CN=Lpdf test signer" -keyout key.pem -out cert.pem
pyhanko sign addsig --field Signature --reason "A test signature" \
    pemder --key key.pem --cert cert.pem --no-pass unsigned.pdf approval-signature.pdf
```

The key was not kept. The certificate is in the signature, and is
self-signed, so a viewer calls the signer unknown until it is trusted: in
Acrobat, the signature's properties, Show Signer's Certificate, Trust, Add
to Trusted Certificates.

Made by the Lpdf authors, under the license of this repository.
