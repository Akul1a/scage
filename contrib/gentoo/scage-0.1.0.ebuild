# Copyright 2026 Gentoo Authors
# Distributed under the terms of the GNU General Public License v2

EAPI=8

CRATES_AUTO=""

inherit cargo

DESCRIPTION="Instant, rootless Linux sandbox for untrusted scripts and binaries"
HOMEPAGE="https://github.com/Akul1a/scage"
SRC_URI="https://github.com/Akul1a/scage/archive/refs/tags/v${PV}.tar.gz -> ${P}.tar.gz"

LICENSE="MIT"
SLOT="0"
KEYWORDS="~amd64 ~arm64"
IUSE=""

DEPEND=""
RDEPEND=""
BDEPEND="virtual/rust"

S="${WORKDIR}/${P}"

src_unpack() {
    default
    cargo_src_unpack
}

src_compile() {
    cargo_src_compile
}

src_install() {
    cargo_src_install
    einstalldocs
    dodoc README.md CHANGELOG.md
}
