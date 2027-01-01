"""Makes test-places.mmdb, the tiny place database the server's tests use.

Every record here is made up for the tests. Run with Python 3 and the `mmdb-writer` and
`netaddr` packages (pip install mmdb-writer netaddr):

    python make.py
"""

from mmdb_writer import MMDBWriter
from netaddr import IPSet

writer = MMDBWriter(
    ip_version=6,
    ipv4_compatible=True,
    database_type="Hushfire-Test-Places",
    languages=["en"],
    description={"en": "Made-up places for Hushfire's tests"},
)
writer.insert_network(
    IPSet(["81.2.69.0/24", "2a02:8000::/32"]),
    {
        "city": {"names": {"en": "Leeds", "sv": "Leeds"}},
        "country": {"iso_code": "GB", "names": {"en": "United Kingdom"}},
    },
)
writer.insert_network(
    IPSet(["89.160.20.0/24"]),
    {"country": {"iso_code": "SE", "names": {"en": "Sweden"}}},
)
writer.to_db_file("test-places.mmdb")
