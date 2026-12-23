"""Run on Linux: python3 test-tickets.py SERVER WWW CERT KEY."""

import contextlib
import pathlib
import socket
import ssl
import subprocess
import sys
import time


@contextlib.contextmanager
def server(binary, root, cert, key, *options):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        address = sock.getsockname()
    with subprocess.Popen([binary, str(address[1]), "1", root, cert, key, *options]) as proc:
        try:
            deadline = time.monotonic() + 10
            while True:
                try:
                    with socket.create_connection(address, timeout=1):
                        break
                except ConnectionRefusedError:
                    if proc.poll() is not None or time.monotonic() >= deadline:
                        raise
                    time.sleep(0.02)
            yield address
        finally:
            proc.terminate()


def main(binary, root, cert, key):
    payload = (pathlib.Path(root) / "api.json").read_bytes()
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    ctx.minimum_version = ctx.maximum_version = ssl.TLSVersion.TLSv1_3
    ctx.check_hostname = False
    ctx.load_verify_locations(cafile=cert)
    ctx.set_ecdh_curve("X25519")

    def exchange(address, ticket=None, *, reuse=False, name="localhost", protocols=("http/1.1",)):
        ctx.set_alpn_protocols(protocols)
        with socket.create_connection(address, timeout=5) as raw:
            with ctx.wrap_socket(raw, server_hostname=name, session=ticket,
                                 suppress_ragged_eofs=False) as tls:
                assert tls.session_reused == reuse, (name, protocols, tls.session_reused)
                tls.sendall(b"GET /api.json HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                response = b"".join(iter(lambda: tls.recv(16384), b""))
                headers, body = response.split(b"\r\n\r\n", 1)
                assert headers.startswith(b"HTTP/1.1 200 ") and body == payload
                return tls.session

    def corrupt_binder(address, ticket, malformed=False):
        ctx.set_alpn_protocols(["http/1.1"])
        wire = ssl.MemoryBIO()
        client = ctx.wrap_bio(ssl.MemoryBIO(), wire, server_hostname="localhost", session=ticket)
        with contextlib.suppress(ssl.SSLWantReadError):
            client.do_handshake()
        hello = bytearray(wire.read())
        # PSK is the last extension. One SHA-256 binder is prefixed by
        # the vector size and the binder length. Keep the identity intact.
        assert hello[-35:-32] == bytes([0, 33, 32])
        hello[-33 if malformed else -1] ^= 1
        with socket.create_connection(address, timeout=5) as raw:
            raw.sendall(hello)
            try:
                first = raw.recv(1)
            except ConnectionResetError:
                return
            assert first in (b"", bytes([21])), "server sent a flight for an invalid binder"

    with server(binary, root, cert, key) as address:
        ticket = exchange(address)
        assert ticket.has_ticket
        corrupt_binder(address, ticket)
        corrupt_binder(address, ticket, malformed=True)
        renewed = exchange(address, ticket, reuse=True)
        assert renewed.has_ticket
        exchange(address, renewed, reuse=True)
        exchange(address, ticket, name="another.example")
        exchange(address, ticket, protocols=())
    with server(binary, root, cert, key) as address:
        assert exchange(address, ticket).has_ticket
    with server(binary, root, cert, key, "no-tickets") as address:
        assert not exchange(address, ticket).has_ticket
    print("TLS 1.3: full, resumed, renewed, invalid binders, SNI, ALPN, rotated, disabled, body and close_notify passed")


if __name__ == "__main__":
    main(*sys.argv[1:])
