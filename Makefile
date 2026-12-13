ifeq ($(OS),Windows_NT)
    SHELL := C:/PROGRA~1/Git/bin/sh.exe
    .SHELLFLAGS := -c
endif

# The public key of the dev pair, which a local build trusts unless LPDF_PUBLIC_KEY is set. The local portal signs
# license keys with its seed (Products:lpdf:SigningKey in the portal's appsettings.local.json), so a local engine
# accepts the keys it mints. CI, release and bench builds set LPDF_PUBLIC_KEY from the repository's secret, and an
# empty value set that way stays empty: only an unset LPDF_PUBLIC_KEY takes the dev key. The engine that build-pages
# and dev-pages copy into the pages tree trusts no key (build-pages-engine).
LPDF_DEV_PUBLIC_KEY := 79b5562e8fe654f94078b112e8a98ba7901f853ae695bed7e0e3910bad049664
LPDF_PUBLIC_KEY ?= $(LPDF_DEV_PUBLIC_KEY)
export LPDF_PUBLIC_KEY

# The lpdf.io site, checked out under repos/, and the portal UI outside this repo that builds its bundles.
PAGES_DIR     ?= repos/lpdf-pages
PORTAL_UI_DIR ?= ../codesense/portal/ui

.PHONY: build-wasm build-wasi build-ffi build-cli test-wasm test-wasi test-ffi test-cli \
        build-sdk-node build-sdk-dotnet build-sdk-php build-sdk-python build-sdk-java \
        build-vscode package-vscode install-vscode \
        test-sdk-node test-sdk-dotnet test-sdk-php test-sdk-python test-sdk-java \
        benchmark benchmark-x gen-fixtures codegen gen-sdk-api check-sdk-api gen-third-party-licenses check-third-party-licenses gen-codegen-corpus check-encryption check-linearization check-attachments check-pdfa check-pdfua check-pdfx check-spot check-facturx check-ocg check-merge check-js-build check-codegen-sdk-node check-codegen-sdk-dotnet check-codegen-sdk-php check-codegen-sdk-python check-codegen-sdk-java check-codegen-sdks check-function-sizes \
        clean-wasm clean-wasi clean-adapter-node clean-adapter-dotnet clean-adapter-php clean-adapter-python clean-adapter-java clean-all \
        build-all test-all example-all \
        example-node example-dotnet example-php example-python example-java \
        clone-adapters sync-license check-license \
        build-portal-ui build-pages-demo build-pages-engine build-pages build-pages-docs check-pages-docs stamp-pages-docs dev-pages meta-pages \
        sync-examples check-examples-sync sync-invoice-map check-invoice-map-sync build-demo-viewer \
        rc-next rc-check rc-vsix package-stats

build-wasm:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Building WASM (node + web)..."
	@echo ""
	wasm-pack build src/core --target nodejs --out-dir ../../dist/node
	wasm-pack build src/core --target web    --out-dir ../../dist/web

build-wasi:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Building WASI binary..."
	@echo ""
	cargo build --manifest-path src/core-wasi/Cargo.toml --release --target wasm32-wasip1
	mkdir -p dist/wasi && cp target/wasm32-wasip1/release/lpdf-wasi.wasm dist/wasi/lpdf.wasm

# The native library the PHP SDK loads through FFI, for Linux with glibc on x86_64 and aarch64: built in a container
# with cargo-zigbuild for glibc 2.17 (scripts/build-ffi.sh), into dist/ffi/liblpdf-linux-<arch>.so. The container
# keeps its own target folder, so its build scripts don't replace this machine's.
build-ffi:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Building the native library (Linux, glibc 2.17)..."
	@echo ""
	docker build -q -t lpdf-ffi-build -f scripts/build-ffi.Dockerfile scripts
	docker volume create lpdf-ffi-cargo >/dev/null
	docker run --rm -e LPDF_PUBLIC_KEY -e LPDF_RELEASE_DATE -e CARGO_TARGET_DIR=//lpdf/target/ffi-linux \
		-v "$(CURDIR)://lpdf" -v lpdf-ffi-cargo://usr/local/cargo/registry -w //lpdf \
		lpdf-ffi-build sh scripts/build-ffi.sh dist/ffi

build-cli:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Building CLI (native)..."
	@echo ""
	cargo build --manifest-path src/cli/Cargo.toml --release
ifeq ($(OS),Windows_NT)
	mkdir -p bin && cp target/release/lpdf.exe bin/lpdf.exe
else
	mkdir -p bin && cp target/release/lpdf bin/lpdf
endif

test-wasm:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Running core tests..."
	@echo ""
	cargo test --manifest-path src/core/Cargo.toml

# check-encryption has the core write encrypted PDFs and opens them with qpdf, which shares no code with the
# engine: each password opens its file, a wrong one is refused, and decrypting gives the unencrypted render
# (`scripts/check-encryption.mjs`). Needs qpdf on the PATH: `apt install qpdf` or `brew install qpdf`.
check-encryption:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking encrypted PDFs with qpdf..."
	@echo ""
	rm -rf target/encryption-samples && mkdir -p target/encryption-samples
	LPDF_ENCRYPT_OUT="$(CURDIR)/target/encryption-samples" cargo test --manifest-path src/core/Cargo.toml --lib writes_samples_for_the_external_check
	node scripts/check-encryption.mjs target/encryption-samples

# check-linearization has the core write linearized PDFs, each with the same document not linearized, and checks them
# with qpdf: --check-linearization reads the hint tables back against the file, --check reads the file, each encrypted
# one opens with each password, and each page shows what the other render's does (`scripts/check-linearization.mjs`).
# Needs qpdf on the PATH.
check-linearization:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking linearized PDFs with qpdf..."
	@echo ""
	rm -rf target/linearize-samples && mkdir -p target/linearize-samples
	LPDF_LINEARIZE_OUT="$(CURDIR)/target/linearize-samples" cargo test --manifest-path src/core/Cargo.toml --lib writes_linearized_samples_for_the_external_check
	node scripts/check-linearization.mjs target/linearize-samples

# check-attachments has the core write the fixture that carries files, and opens it with qpdf: each file is listed with
# its type and date, and comes back whole (`scripts/check-attachments.mjs`). Needs qpdf on the PATH.
check-attachments:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking the files a PDF carries with qpdf..."
	@echo ""
	rm -rf target/attachment-samples && mkdir -p target/attachment-samples
	LPDF_ATTACHMENTS_OUT="$(CURDIR)/target/attachment-samples" cargo test --manifest-path src/core/Cargo.toml --lib writes_attachment_samples_for_the_external_check
	node scripts/check-attachments.mjs target/attachment-samples

# check-pdfa has the core write the PDF/A fixtures and validates them with veraPDF, the PDF Association's reference
# validator, which reads the level each file declares, and with qpdf (`scripts/check-pdfa.mjs`). Needs Docker, which
# runs veraPDF's image, and qpdf on the PATH: `apt install qpdf` or `brew install qpdf`.
check-pdfa:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking PDF/A files with veraPDF and qpdf..."
	@echo ""
	rm -rf target/pdfa-samples && mkdir -p target/pdfa-samples
	LPDF_PDFA_OUT="$(CURDIR)/target/pdfa-samples" cargo test --manifest-path src/core/Cargo.toml --lib writes_pdfa_samples_for_the_external_check
	node scripts/check-pdfa.mjs target/pdfa-samples

# check-pdfua has the core write the PDF/UA fixture, alone and as PDF/A-2u too, and validates it with veraPDF's PDF/UA-1
# profile (and PDF/A-2u's for the second) and with qpdf (`scripts/check-pdfa.mjs`). Needs Docker and qpdf, as check-pdfa.
check-pdfua:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking PDF/UA files with veraPDF and qpdf..."
	@echo ""
	rm -rf target/pdfua-samples && mkdir -p target/pdfua-samples
	LPDF_PDFUA_OUT="$(CURDIR)/target/pdfua-samples" cargo test --manifest-path src/core/Cargo.toml --lib writes_pdfua_samples_for_the_external_check
	node scripts/check-pdfa.mjs target/pdfua-samples pdfua

# check-pdfx has the core write the PDF/X fixture and opens it with qpdf: the file's structure, and the page boxes, output
# intent, metadata and Info keys PDF/X-4 asks for, read back by a parser that shares no code with ours
# (`scripts/check-pdfx.mjs`). No free tool validates PDF/X itself; Acrobat Pro's Preflight does, by hand, on the RC.
# Needs qpdf on the PATH.
check-pdfx:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking the PDF/X file with qpdf..."
	@echo ""
	rm -rf target/pdfx-samples && mkdir -p target/pdfx-samples
	LPDF_PDFX_OUT="$(CURDIR)/target/pdfx-samples" cargo test --manifest-path src/core/Cargo.toml --lib writes_the_pdfx_sample_for_the_external_check
	node scripts/check-pdfx.mjs target/pdfx-samples

# check-spot has the core write a page of spot colors and renders its plates with Ghostscript's tiffsep device, one file a
# plate, in Docker (`scripts/check-spot.Dockerfile`): each ink on its own plate, a tint at its percentage, a gradient of
# tints, and the process plates printed under an ink that overprints and empty under one that doesn't
# (`scripts/check-spot.mjs`). Needs Docker.
check-spot:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking the plates of spot colors with Ghostscript..."
	@echo ""
	rm -rf target/spot-samples && mkdir -p target/spot-samples
	LPDF_SPOT_OUT="$(CURDIR)/target/spot-samples" cargo test --manifest-path src/core/Cargo.toml --lib writes_the_spot_sample_for_the_external_check
	docker build -q -t lpdf-check-spot -f scripts/check-spot.Dockerfile scripts
	node scripts/check-spot.mjs target/spot-samples

# check-facturx has the core write the Factur-X samples and validates them with the Mustang CLI, the open checker of
# Factur-X and ZUGFeRD, which runs veraPDF inside it and reads the invoice's metadata and XML: a PDF it calls invalid
# fails the check, and so does a copy with a wrong fx:ConformanceLevel that it passes (`scripts/check-facturx.mjs`). Needs
# Java 11 or later on the PATH; the script downloads the CLI, pinned to its version and checksum, into target/mustang.
check-facturx:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking Factur-X invoices with the Mustang CLI..."
	@echo ""
	rm -rf target/facturx-samples && mkdir -p target/facturx-samples
	LPDF_FACTURX_OUT="$(CURDIR)/target/facturx-samples" cargo test --manifest-path src/core/Cargo.toml --lib writes_facturx_samples_for_the_external_check
	node scripts/check-facturx.mjs target/facturx-samples

# check-ocg has the core write the samples of optional content (ocg) and renders them with pdf.js, Firefox's viewer, as it
# shows a page and as it prints one: print content must show only in print and screen content only on screen, on every
# page; a PDF/A or PDF/UA file must show both, and a PDF/X file the print version (`scripts/check-ocg.mjs`). Installs pdf.js in target/pdfjs on
# first use; needs Node and npm.
PDFJS_VERSION ?= 5.6.205
check-ocg:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking optional content with pdf.js..."
	@echo ""
	test -f target/pdfjs/node_modules/pdfjs-dist/package.json && grep -q '"version": "$(PDFJS_VERSION)"' target/pdfjs/node_modules/pdfjs-dist/package.json \
		|| npm install --prefix target/pdfjs --no-audit --no-fund --no-save pdfjs-dist@$(PDFJS_VERSION)
	rm -rf target/ocg-samples && mkdir -p target/ocg-samples
	LPDF_OCG_OUT="$(CURDIR)/target/ocg-samples" cargo test --manifest-path src/core/Cargo.toml --lib writes_ocg_samples_for_the_external_check
	node scripts/check-ocg.mjs target/ocg-samples target/pdfjs

# check-merge has the core merge every file of the corpus (`test/merge-corpus`) and a set of files built for the
# structures it lacks, each alone and all in one PDF with a blank side after each document of odd length, and split each
# into a piece for each page, and one into runs and scopes, and checks the output with two readers that share no code
# with the core: qpdf (`qpdf --check`, no warning) and pdf.js, which renders each page of a source and the page that
# stands for it as it prints one, and compares them (`scripts/check-merge.mjs`). Installs pdf.js in target/pdfjs on first
# use; needs Node, npm and qpdf. `MERGE_PNG=<folder>` keeps the pairs that differ.
check-merge:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking merged and split PDFs with qpdf and pdf.js..."
	@echo ""
	test -f target/pdfjs/node_modules/pdfjs-dist/package.json && grep -q '"version": "$(PDFJS_VERSION)"' target/pdfjs/node_modules/pdfjs-dist/package.json \
		|| npm install --prefix target/pdfjs --no-audit --no-fund --no-save pdfjs-dist@$(PDFJS_VERSION)
	rm -rf target/merge-samples && mkdir -p target/merge-samples
	LPDF_MERGE_OUT="$(CURDIR)/target/merge-samples" cargo test --manifest-path src/core/Cargo.toml --lib -- \
		writes_merge_samples_for_the_external_check writes_split_samples_for_the_external_check
	node scripts/check-merge.mjs target/merge-samples target/pdfjs $(if $(MERGE_PNG),--png $(MERGE_PNG))

# check-js-build builds the engine for Node as the release does, with wasm-pack and its wasm-opt, and runs it through a
# render, renders encrypted with AES-256 and RC4-128, merges and splits (`scripts/check-js-build.mjs`): the core's tests run
# natively, so they can't see a fault that only the JS build's code has. Needs wasm-pack, the wasm32-unknown-unknown
# target and Node.
check-js-build:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking the JS build of the engine..."
	@echo ""
	wasm-pack build src/core --target nodejs --out-dir ../../dist/node
	node scripts/check-js-build.mjs dist/node

# check-function-sizes builds the WASI engine and fails when one of its functions is over 40 KB: the Java SDK compiles
# each function to one JVM method, which holds at most 64 KB of bytecode, and its bytecode comes to as much as 1.6 times
# the function's size in the WASM (`scripts/check-function-sizes.mjs`). It reads the WASM alone; needs Node.
check-function-sizes: build-wasi
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking the size of the engine's functions..."
	@echo ""
	node --test scripts/check-function-sizes.test.mjs
	node scripts/check-function-sizes.mjs dist/wasi/lpdf.wasm

# The license and copyright notices of the Rust crates the engine links, which every package that ships the engine
# carries (`scripts/third-party-licenses.mjs`): one file at the root, with each crate's license and license text.
# gen-third-party-licenses writes it; check-third-party-licenses fails if the file isn't what the engine's dependencies
# give, or a crate has a license the script doesn't accept. Both need Node and cargo, and read the crates' sources
# from the Cargo cache. Core's CI runs the check on every change; the release attaches the file.
gen-third-party-licenses:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Generating THIRD_PARTY_LICENSES_ENGINE.txt from the engine's dependencies..."
	@echo ""
	node scripts/third-party-licenses.mjs

check-third-party-licenses:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking THIRD_PARTY_LICENSES_ENGINE.txt against the engine's dependencies..."
	@echo ""
	node --test scripts/third-party-licenses.test.mjs
	node scripts/third-party-licenses.mjs --check

# The code `codegen` writes for each language is built with the SDK of that language, which renders it and the XML it was
# written from through one engine, and the two PDFs have to be the same (`scripts/check-codegen-sdk.mjs`). The documents
# are the fixtures and test/codegen-corpus.json; the engine files that hold codegen are dist/node. Each SDK's CI runs
# the same script against the core tag it builds against. PHP and Python run in the SDK's image, as their tests do.
check-codegen-sdk-node: build-sdk-node
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking the code codegen writes for the Node SDK..."
	@echo ""
	node scripts/check-codegen-sdk.mjs --sdk node=repos/lpdf-js

check-codegen-sdk-dotnet: build-sdk-dotnet build-wasm
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking the code codegen writes for the .NET SDK..."
	@echo ""
	node scripts/check-codegen-sdk.mjs --sdk dotnet=repos/lpdf-dotnet

check-codegen-sdk-php: build-sdk-php build-wasm
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking the code codegen writes for the PHP SDK..."
	@echo ""
	node scripts/check-codegen-sdk.mjs --sdk php=repos/lpdf-php --docker lpdf-php \
		--mount "$(CURDIR)/repos/lpdf-php/src://app/src" \
		--mount "$(CURDIR)/dist/wasi/lpdf.wasm://app/resources/lpdf-wasi.wasm" \
		--mount "$(CURDIR)/dist/ffi://app/resources/lib"

check-codegen-sdk-python: build-sdk-python build-wasm
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking the code codegen writes for the Python SDK..."
	@echo ""
	node scripts/check-codegen-sdk.mjs --sdk python=repos/lpdf-python --docker lpdf-python \
		--mount "$(CURDIR)/repos/lpdf-python/src/lpdf://app/lpdf" \
		--mount "$(CURDIR)/repos/lpdf-python/resources://app/resources"

check-codegen-sdk-java: build-sdk-java build-wasm
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking the code codegen writes for the Java SDK..."
	@echo ""
	node scripts/check-codegen-sdk.mjs --sdk java=repos/lpdf-java

check-codegen-sdks: check-codegen-sdk-node check-codegen-sdk-dotnet check-codegen-sdk-php check-codegen-sdk-python check-codegen-sdk-java

test-wasi: test-wasm
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Running WASI tests..."
	@echo ""
	cargo test --manifest-path src/core-wasi/Cargo.toml

# The native library's tests, on this machine: the core's and the WASI binary's again, and its own (`lpdf_invoke`).
test-ffi: test-wasm
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Running native library tests..."
	@echo ""
	cargo test --manifest-path src/core-ffi/Cargo.toml

test-cli:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Running CLI tests..."
	@echo ""
	cargo test --manifest-path src/cli/Cargo.toml

benchmark:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Running benchmarks (xs–xl)..."
	@echo ""
	cargo bench --manifest-path src/core/Cargo.toml --bench pipeline --bench images --bench fonts -- "parse_xml/|layout/|end_to_end/|data/|layers/|images/|qr/|linear/|subsetting/|image/"

benchmark-x:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Running extended benchmarks (xxl + max)..."
	@echo ">>> Warning: this may take 10+ minutes."
	@echo ""
	cargo bench --manifest-path src/core/Cargo.toml --bench pipeline -- "parse_xml_x/|layout_x/|end_to_end_x/"

gen-fixtures:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Generating benchmark fixtures..."
	@echo ""
	cargo run --manifest-path src/core/Cargo.toml --bin gen_fixtures -- --all --data --out test/fixtures

codegen:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Running codegen..."
	@echo ""
	@if [ -z "$(INPUT)" ]; then echo "ERROR: INPUT is required. Usage: make codegen INPUT=invoice.xml TARGET=js OUTPUT=out/invoice.ts"; exit 1; fi
	@if [ -z "$(TARGET)" ]; then echo "ERROR: TARGET is required. Usage: make codegen INPUT=invoice.xml TARGET=js OUTPUT=out/invoice.ts"; exit 1; fi
	cargo run --manifest-path src/core/Cargo.toml --bin codegen -- \
		--input $(INPUT) \
		--target $(TARGET) \
		$(if $(OUTPUT),--output $(OUTPUT))

build-sdk-node: build-wasm
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Building Node adapter..."
	@echo ""
	mkdir -p repos/lpdf-js/wasm && cp dist/node/lpdf.js dist/node/lpdf.d.ts dist/node/lpdf_bg.wasm repos/lpdf-js/wasm/ && cp dist/web/lpdf.js repos/lpdf-js/wasm/lpdf-web.js && cp THIRD_PARTY_LICENSES_ENGINE.txt repos/lpdf-js/wasm/
	cd repos/lpdf-js && npm install && npm run build

test-sdk-node: build-sdk-node
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Testing Node adapter..."
	@echo ""
	cd repos/lpdf-js && npm test

build-sdk-dotnet: build-wasi
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Building .NET adapter..."
	@echo ""
	mkdir -p repos/lpdf-dotnet/wasm && cp dist/wasi/lpdf.wasm repos/lpdf-dotnet/wasm/lpdf.wasm && cp THIRD_PARTY_LICENSES_ENGINE.txt repos/lpdf-dotnet/wasm/
	cd repos/lpdf-dotnet && dotnet build Lpdf.csproj -c Release

test-sdk-dotnet: build-sdk-dotnet
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Testing .NET adapter..."
	@echo ""
	cd repos/lpdf-dotnet && dotnet test

# The PHP repo commits resources/lpdf-wasi.wasm and the native libraries in resources/lib, the release builds that
# Packagist serves. A local build trusts only the dev key, so it must never land there: local runs mount it
# over the image's copy instead.
PHP_WASM_MOUNT = -v "$(CURDIR)/dist/wasi/lpdf.wasm://app/resources/lpdf-wasi.wasm" -v "$(CURDIR)/dist/ffi://app/resources/lib"

# Endive's Maven plugin compiles the engine in wasm/lpdf.wasm to JVM classes as the jar is built. Needs a JDK 17 or
# later and Maven.
build-sdk-java: build-wasi
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Building Java adapter..."
	@echo ""
	mkdir -p repos/lpdf-java/wasm && cp dist/wasi/lpdf.wasm repos/lpdf-java/wasm/lpdf.wasm && cp THIRD_PARTY_LICENSES_ENGINE.txt repos/lpdf-java/wasm/
	cd repos/lpdf-java && mvn -B -q package -DskipTests

test-sdk-java: build-sdk-java
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Testing Java adapter..."
	@echo ""
	cd repos/lpdf-java && mvn -B test

build-sdk-php: build-wasi build-ffi
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Building PHP adapter..."
	@echo ""
	cp THIRD_PARTY_LICENSES_ENGINE.txt repos/lpdf-php/resources/
	docker build -t lpdf-php repos/lpdf-php

# Through both runners: the image has the FFI extension, so `auto` picks the native library, and the tests that name
# a runner run through each (RunnerSupport in the PHP repo). The image is Linux on this machine's CPU.
test-sdk-php: build-sdk-php
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Testing PHP adapter..."
	@echo ""
	docker run --rm \
		-v "$(CURDIR)/repos/lpdf-php/src://app/src" \
		-v "$(CURDIR)/repos/lpdf-php/test://app/test" \
		-v "$(CURDIR)/test/fixtures://app/test/fixtures" \
		-v "$(CURDIR)/test/snapshots://app/test/snapshots" \
		-v "$(CURDIR)/test/assets://app/test/assets" \
		$(PHP_WASM_MOUNT) \
		-e LPDF_TEST_RUNNERS=ffi,wasm -e LPDF_TEST_AUTO=ffi \
		-w //app lpdf-php php vendor/bin/phpunit test

build-sdk-python: build-wasi
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Building Python adapter..."
	@echo ""
	mkdir -p repos/lpdf-python/resources && cp dist/wasi/lpdf.wasm repos/lpdf-python/resources/lpdf-wasi.wasm && cp THIRD_PARTY_LICENSES_ENGINE.txt repos/lpdf-python/resources/
	docker build -t lpdf-python repos/lpdf-python

test-sdk-python: build-sdk-python
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Testing Python adapter..."
	@echo ""
	docker run --rm \
		-v "$(CURDIR)/repos/lpdf-python/src/lpdf://app/lpdf" \
		-v "$(CURDIR)/repos/lpdf-python/tests://app/tests" \
		-v "$(CURDIR)/test/fixtures://app/test/fixtures" \
		-v "$(CURDIR)/test/snapshots://app/test/snapshots" \
		-v "$(CURDIR)/test/assets://app/test/assets" \
		-v "$(CURDIR)/repos/lpdf-python/resources://app/resources" \
		-w //app lpdf-python python -m pytest tests -v

build-all: clean-all build-wasm build-wasi build-sdk-node build-sdk-dotnet build-sdk-php build-sdk-python build-sdk-java build-vscode build-pages

# The attribute classes and constants of the five SDKs follow from schema/lpdf.xsd. gen-sdk-api writes them;
# check-sdk-api fails if a generated file differs from what the schema gives, or if any SDK class, written by
# hand or generated, has other attributes than the schema's element.
gen-sdk-api:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Generating the SDK attribute classes and constants from the schema..."
	@echo ""
	node scripts/gen-sdk-api.mjs

check-sdk-api:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking the SDKs against the schema..."
	@echo ""
	node scripts/gen-sdk-api.mjs --check
	node scripts/check-sdk-parity.mjs

# The documents the SDKs' codegen check renders are those attribute_effects builds, written to
# test/codegen-corpus.json. gen-codegen-corpus writes the file; `cargo test` fails when it differs from the test's.
gen-codegen-corpus:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Writing the codegen corpus from attribute_effects..."
	@echo ""
	UPDATE_CODEGEN_CORPUS=1 cargo test --manifest-path src/core/Cargo.toml the_codegen_corpus_is_current -- --nocapture

test-all: check-sdk-api test-wasm test-wasi test-ffi test-cli test-sdk-node test-sdk-dotnet test-sdk-php test-sdk-python test-sdk-java check-codegen-sdks

example-all: example-node example-dotnet example-php example-python example-java

clone-adapters:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Cloning adapter repos into repos/..."
	@echo ""
	git clone https://github.com/lpdfio/lpdf-js     repos/lpdf-js
	git clone https://github.com/lpdfio/lpdf-dotnet repos/lpdf-dotnet
	git clone https://github.com/lpdfio/lpdf-python repos/lpdf-python
	git clone https://github.com/lpdfio/lpdf-php    repos/lpdf-php
	git clone https://github.com/lpdfio/lpdf-java   repos/lpdf-java
	git clone https://github.com/lpdfio/lpdf-vscode repos/lpdf-vscode

clean-wasm:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Cleaning WASM artifacts..."
	@echo ""
	cargo clean --manifest-path src/core/Cargo.toml
	rm -rf dist/node dist/web dist/pages-web

clean-wasi:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Cleaning WASI artifacts..."
	@echo ""
	cargo clean --manifest-path src/core-wasi/Cargo.toml
	rm -rf dist/wasi

clean-adapter-node:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Cleaning Node adapter..."
	@echo ""
	rm -rf repos/lpdf-js/dist repos/lpdf-js/node_modules

clean-adapter-dotnet:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Cleaning .NET adapter..."
	@echo ""
	cd repos/lpdf-dotnet && dotnet clean

clean-adapter-php:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Cleaning PHP adapter..."
	@echo ""
	docker rmi lpdf-php || true

clean-adapter-python:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Cleaning Python adapter..."
	@echo ""
	docker rmi lpdf-python || true

clean-adapter-java:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Cleaning Java adapter..."
	@echo ""
	cd repos/lpdf-java && mvn -B -q clean

clean-all: clean-wasm clean-wasi clean-adapter-node clean-adapter-dotnet clean-adapter-php clean-adapter-python clean-adapter-java

example-node:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Running Node example..."
	@echo ""
	cd repos/lpdf-js && npx ts-node example/example.ts&& npx ts-node example/example2.ts && npx ts-node example/encrypt-permissions-only.ts && npx ts-node example/encrypt-open-password.ts && npx ts-node example/example-data.ts

example-dotnet:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Running .NET example..."
	@echo ""
	dotnet run --project repos/lpdf-dotnet/example/LpdfExample.csproj

example-php:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Running PHP example..."
	@echo ""
	mkdir -p tmp/sdk-examples
	docker run --rm \
		$(PHP_WASM_MOUNT) \
		-v "$(CURDIR)/repos/lpdf-php/example://app/repos/lpdf-php/example" \
		-v "$(CURDIR)/examples://app/examples" \
		-v "$(CURDIR)/tmp/sdk-examples://app/tmp/sdk-examples" \
		-w //app lpdf-php php repos/lpdf-php/example/example.php
	docker run --rm \
		$(PHP_WASM_MOUNT) \
		-v "$(CURDIR)/repos/lpdf-php/example://app/repos/lpdf-php/example" \
		-v "$(CURDIR)/test/fixtures://app/test/fixtures" \
		-v "$(CURDIR)/tmp/sdk-examples://app/tmp/sdk-examples" \
		-w //app lpdf-php php repos/lpdf-php/example/encrypt-permissions-only.php
	docker run --rm \
		$(PHP_WASM_MOUNT) \
		-v "$(CURDIR)/repos/lpdf-php/example://app/repos/lpdf-php/example" \
		-v "$(CURDIR)/test/fixtures://app/test/fixtures" \
		-v "$(CURDIR)/tmp/sdk-examples://app/tmp/sdk-examples" \
		-w //app lpdf-php php repos/lpdf-php/example/encrypt-open-password.php
	docker run --rm \
		$(PHP_WASM_MOUNT) \
		-v "$(CURDIR)/repos/lpdf-php/example://app/repos/lpdf-php/example" \
		-v "$(CURDIR)/examples://app/examples" \
		-v "$(CURDIR)/tmp/sdk-examples://app/tmp/sdk-examples" \
		-w //app lpdf-php php repos/lpdf-php/example/example-data.php
	docker run --rm \
		$(PHP_WASM_MOUNT) \
		-v "$(CURDIR)/repos/lpdf-php/example://app/repos/lpdf-php/example" \
		-v "$(CURDIR)/tmp/sdk-examples://app/tmp/sdk-examples" \
		-w //app lpdf-php php repos/lpdf-php/example/example_canvas.php

example-python:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Running Python example..."
	@echo ""
	mkdir -p tmp/sdk-examples
	docker run --rm \
		-v "$(CURDIR)/repos/lpdf-python/src/lpdf://app/lpdf" \
		-v "$(CURDIR)/repos/lpdf-python/example://app/example" \
		-v "$(CURDIR)/repos/lpdf-python/resources://app/resources" \
		-v "$(CURDIR)/examples://app/examples" \
		-v "$(CURDIR)/tmp/sdk-examples://app/tmp/sdk-examples" \
		-w //app lpdf-python python example/example.py
	docker run --rm \
		-v "$(CURDIR)/repos/lpdf-python/src/lpdf://app/lpdf" \
		-v "$(CURDIR)/repos/lpdf-python/example://app/example" \
		-v "$(CURDIR)/repos/lpdf-python/resources://app/resources" \
		-v "$(CURDIR)/test/fixtures://app/test/fixtures" \
		-v "$(CURDIR)/tmp/sdk-examples://app/tmp/sdk-examples" \
		-w //app lpdf-python python example/encrypt-permissions-only.py
	docker run --rm \
		-v "$(CURDIR)/repos/lpdf-python/src/lpdf://app/lpdf" \
		-v "$(CURDIR)/repos/lpdf-python/example://app/example" \
		-v "$(CURDIR)/repos/lpdf-python/resources://app/resources" \
		-v "$(CURDIR)/test/fixtures://app/test/fixtures" \
		-v "$(CURDIR)/tmp/sdk-examples://app/tmp/sdk-examples" \
		-w //app lpdf-python python example/encrypt-open-password.py
	docker run --rm \
		-v "$(CURDIR)/repos/lpdf-python/src/lpdf://app/lpdf" \
		-v "$(CURDIR)/repos/lpdf-python/example://app/example" \
		-v "$(CURDIR)/repos/lpdf-python/resources://app/resources" \
		-v "$(CURDIR)/examples://app/examples" \
		-v "$(CURDIR)/tmp/sdk-examples://app/tmp/sdk-examples" \
		-w //app lpdf-python python example/example-data.py

# Java's class path separator, which the JVM takes from the platform: ';' on Windows, ':' elsewhere.
ifeq ($(OS),Windows_NT)
    JAVA_PATH_SEP := ;
else
    JAVA_PATH_SEP := :
endif

# Runs on the SDK's classes and Endive's jars, in Java's source-file mode, after 'make build-sdk-java'.
example-java:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Running Java example..."
	@echo ""
	cd repos/lpdf-java && mvn -B -q dependency:build-classpath -DincludeScope=runtime -Dmdep.outputFile=target/classpath.txt
	java -cp "repos/lpdf-java/target/classes$(JAVA_PATH_SEP)$$(cat repos/lpdf-java/target/classpath.txt)" repos/lpdf-java/example/Example.java .

build-vscode: build-wasm
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Building VS Code adapter..."
	@echo ""
	mkdir -p repos/lpdf-vscode/wasm && mkdir -p repos/lpdf-vscode/schema
	cp dist/node/lpdf.js      repos/lpdf-vscode/wasm/ && cp dist/node/lpdf_bg.wasm repos/lpdf-vscode/wasm/ && cp dist/node/lpdf.d.ts repos/lpdf-vscode/wasm/ && cp THIRD_PARTY_LICENSES_ENGINE.txt repos/lpdf-vscode/wasm/ && cp schema/lpdf.xsd repos/lpdf-vscode/schema/
	rm -rf repos/lpdf-vscode/skills && mkdir -p repos/lpdf-vscode/skills && cp -R skills/lpdf repos/lpdf-vscode/skills/
	cd repos/lpdf-vscode && npm install && npm run build

package-vscode: build-vscode
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Packaging VS Code extension..."
	@echo ""
	cd repos/lpdf-vscode && npx vsce package --out lpdf.vsix --baseContentUrl https://github.com/lpdfio/lpdf-vscode/raw/HEAD

# `code`, not code.cmd: the Mac has only `code`, and on Windows Git's sh runs the `code` script that sits next to
# code.cmd. It has to be on PATH (on the Mac: "Install 'code' command in PATH" in VS Code's command palette).
install-vscode: package-vscode
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Installing VS Code extension..."
	@echo ""
	code --install-extension repos/lpdf-vscode/lpdf.vsix --force

sync-license:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Syncing LICENSE from root to all copies..."
	@echo ""
	@$(SHELL) -c "cp LICENSE src/core/LICENSE"
	@$(SHELL) -c "test -d '$(PAGES_DIR)'  && cp LICENSE '$(PAGES_DIR)/www/content/LICENSE.md' || true"
	@$(SHELL) -c "test -d repos/lpdf-js      && cp LICENSE repos/lpdf-js/LICENSE      || true"
	@$(SHELL) -c "test -d repos/lpdf-dotnet  && cp LICENSE repos/lpdf-dotnet/LICENSE  || true"
	@$(SHELL) -c "test -d repos/lpdf-php     && cp LICENSE repos/lpdf-php/LICENSE     || true"
	@$(SHELL) -c "test -d repos/lpdf-python  && cp LICENSE repos/lpdf-python/LICENSE  || true"
	@$(SHELL) -c "test -d repos/lpdf-java    && cp LICENSE repos/lpdf-java/LICENSE    || true"
# repos/lpdf-vscode is not synced: the extension has its own two-part LICENSE (MIT code + engine terms).
	@echo "Done. Commit changes in the pages repo and each adapter repo separately."

check-license:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Checking LICENSE copies are in sync..."
	@echo ""
	@$(SHELL) -c "diff LICENSE src/core/LICENSE          || (echo 'ERROR: src/core/LICENSE differs from root LICENSE' && exit 1)"
	@$(SHELL) -c "test ! -d '$(PAGES_DIR)'  || diff LICENSE '$(PAGES_DIR)/www/content/LICENSE.md' || (echo 'ERROR: $(PAGES_DIR)/www/content/LICENSE.md differs from root LICENSE' && exit 1)"
	@$(SHELL) -c "test ! -d repos/lpdf-js      || diff LICENSE repos/lpdf-js/LICENSE      || (echo 'ERROR: repos/lpdf-js/LICENSE differs from root LICENSE' && exit 1)"
	@$(SHELL) -c "test ! -d repos/lpdf-dotnet  || diff LICENSE repos/lpdf-dotnet/LICENSE  || (echo 'ERROR: repos/lpdf-dotnet/LICENSE differs from root LICENSE' && exit 1)"
	@$(SHELL) -c "test ! -d repos/lpdf-php     || diff LICENSE repos/lpdf-php/LICENSE     || (echo 'ERROR: repos/lpdf-php/LICENSE differs from root LICENSE' && exit 1)"
	@$(SHELL) -c "test ! -d repos/lpdf-python  || diff LICENSE repos/lpdf-python/LICENSE  || (echo 'ERROR: repos/lpdf-python/LICENSE differs from root LICENSE' && exit 1)"
	@$(SHELL) -c "test ! -d repos/lpdf-java    || diff LICENSE repos/lpdf-java/LICENSE    || (echo 'ERROR: repos/lpdf-java/LICENSE differs from root LICENSE' && exit 1)"
	@echo "OK"

# ── Release candidate ─────────────────────────────────────────────────────────
# Interactive: works out the next vX.Y.0-rc.N from GitHub's tags, shows the
# commit and what changed, and pushes the tag only after you confirm. The push
# starts release.yml's RC job; nothing reaches a package registry. The
# "Cut release candidate" button on GitHub's Actions tab does the same.
# Lpdf-devcycle.md §4.2.
#   make rc-next                  next minor after the latest release
#   make rc-next VERSION=v1.0.0   a specific version, e.g. a major bump
rc-next:
	@$(SHELL) scripts/rc-next.sh "$(VERSION)"

# Read-only status of a release candidate: core's run, the six rc.yml runs and the
# pages run (the docs' engine copy), what failed and why, and, when all passed, the
# pre-filled release link.
#   make rc-check                   the newest RC on GitHub
#   make rc-check RC=v0.19.0-rc.2   a specific one
rc-check:
	@node scripts/rc-check.mjs "$(RC)"

# Shows how often the packages were downloaded, all time, from each registry's public stats API.
package-stats:
	@node scripts/package-stats.mjs

# Downloads the .vsix that lpdf-vscode's rc.yml built for a release candidate
# into repos/lpdf-vscode/.rc/<tag>/, and prints how to install and check it. Needs gh.
#   make rc-vsix                    the newest RC lpdf-vscode built
#   make rc-vsix RC=v0.25.0-rc.2    a specific one
rc-vsix:
	@node scripts/rc-vsix.mjs "$(RC)"

# ── Portal UI bundle ───────────────────────────────────────────────────────────
# build:pages writes lpdf-pages*.js (one bundle for each kind of page) and lpdf-docs.js
# straight into the pages asset tree with __PORTAL_URL__ / __PAGES_URL__ sentinels,
# ignoring .env.local.  The pages deploy workflow owns the sed replacement for each
# environment.
build-portal-ui:
	cd "$(PORTAL_UI_DIR)" && npm run build:pages

# ── Pages demo bundle ─────────────────────────────────────────────────────────
# Builds the standalone demo sub-project in $(PAGES_DIR)/ui/.
build-pages-demo:
	cd "$(PAGES_DIR)/ui" && CI=true npm run build

# ── Pages SEO meta sync ───────────────────────────────────────────────────────
meta-pages:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Syncing SEO meta from sitemap.yaml..."
	@echo ""
	node "$(PAGES_DIR)/update-meta.mjs"

# ── Pages docs stamp ──────────────────────────────────────────────────────────
# Records which core the docs describe (the last release, how far this checkout is past it, the commit)
# in docs-site/engine.json. The docs header shows it beside the revision of the pages build. Commit the
# file with the assets it describes. build-pages and dev-pages run this, since they are what copy the
# engine into the pages tree.
stamp-pages-docs:
	@test -d "$(PAGES_DIR)/docs-site" || (echo "ERROR: docs-site not found at $(PAGES_DIR)/docs-site" && exit 1)
	node scripts/stamp-docs.mjs "$(PAGES_DIR)/docs-site/engine.json"

# ── Examples ─────────────────────────────────────────────────────────────────
# examples/ holds the seven examples, from the admission letter to the book, and is the one source of them. The VS Code
# extension offers them as templates (repos/lpdf-vscode/templates), and the demo on lpdf.io and the docs show them (both in
# $(PAGES_DIR)); sync-examples copies them to all three, and build-pages runs it. The docs build renders each one to
# a PDF itself, with the engine of the site, for the viewer on its page. check-examples-sync fails if a copy is not what
# sync-examples would write.
sync-examples:
	node scripts/sync-examples.mjs

check-examples-sync:
	node scripts/sync-examples.mjs --check

# ── The default invoice map ──────────────────────────────────────────────────
# src/core/assets/cross-industry-invoice-map.xml is Lpdf's default map for LCrossIndustryInvoice, which the engine
# embeds. sync-invoice-map copies it to $(PAGES_DIR)/www/schema as a download, beside lpdf.xsd, and writes the docs page
# that lists its names from it; build-pages runs it. check-invoice-map-sync fails if either is not what it would write.
sync-invoice-map:
	node scripts/sync-invoice-map.mjs

check-invoice-map-sync:
	node scripts/sync-invoice-map.mjs --check

# The demo's PDF viewer is the extension's, so a change to the viewer or its page reaches the demo through this.
# It builds the extension's TypeScript, which has the function that makes the page, but not its engine.
build-demo-viewer:
	cd repos/lpdf-vscode && npm run build
	node scripts/build-demo-viewer.mjs

# ── Pages docs site ───────────────────────────────────────────────────────────
# The Starlight docs in $(PAGES_DIR)/docs-site. The pages deploy workflow builds them itself; this is for
# looking at them locally, where lpdf.local/docs serves docs-site/dist. The code tabs and the example
# check read the demo WASM that build-pages copies into the pages tree, so after an engine change run
# build-pages first.
build-pages-docs:
	@test -d "$(PAGES_DIR)/docs-site" || (echo "ERROR: docs-site not found at $(PAGES_DIR)/docs-site" && exit 1)
	cd "$(PAGES_DIR)/docs-site" && (test -d node_modules || npm ci) && npm run build

# Renders every XML example in the docs with the engine copy in the pages tree, and fails if the engine
# rejects one. It then runs the code the generator writes for each one with the SDK that build-sdk-node
# built in repos/lpdf-js, so the docs of an element that is not released yet pass. Without that build it
# uses the published SDK in the docs site's node_modules, which needs npm ci.
check-pages-docs:
	@test -d "$(PAGES_DIR)/docs-site" || (echo "ERROR: docs-site not found at $(PAGES_DIR)/docs-site" && exit 1)
	cd "$(PAGES_DIR)/docs-site" && $(if $(wildcard repos/lpdf-js/dist/index.js),LPDF_SDK_DIR="$(abspath repos/lpdf-js)" )npm run check

# ── Pages asset sync ──────────────────────────────────────────────────────────
# The engine copy of the pages tree, built with no trusted key, so it accepts no license key. lpdf-pages tracks the
# copy that build-pages and dev-pages write there and deploys it to lpdf.io, where an engine that trusts the dev pair
# would accept keys signed with the portal tests' seed. The demo and the docs pass no license key.
build-pages-engine:
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Building the pages' WASM (web, no trusted key)..."
	@echo ""
	LPDF_PUBLIC_KEY= wasm-pack build src/core --target web --out-dir ../../dist/pages-web

# Copies the pages' engine and the demo bundle+assets into the pages asset tree.
# The portal bundles are already in place: build-portal-ui writes them there.
# It ends by stamping the docs with this core and rendering their examples with the refreshed engine,
# so an engine change that breaks one fails here, and the docs get fixed in the same change.
build-pages: build-pages-engine build-portal-ui sync-examples sync-invoice-map build-demo-viewer build-pages-demo
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Copying pages assets..."
	@echo ""
	@test -d "$(PAGES_DIR)/www" || (echo "ERROR: pages checkout not found at $(PAGES_DIR)" && exit 1)
	cp dist/pages-web/lpdf.js "$(PAGES_DIR)/ui/demo/lpdf-web.js" && \
	cp dist/pages-web/lpdf_bg.wasm "$(PAGES_DIR)/ui/demo/lpdf_bg.wasm" && \
	echo ">>> $(PAGES_DIR)/ui/demo WASM updated." && \
	rm -rf tmp/lpdf-demo && mkdir -p tmp/lpdf-demo && \
	cp -r "$(PAGES_DIR)/ui/demo/." tmp/lpdf-demo/ && \
	cp "$(PAGES_DIR)/ui/dist/lpdf-demo.js" tmp/lpdf-demo/lpdf-demo.js && \
	rm -rf "$(PAGES_DIR)/www/assets/js/lpdf-demo" && \
	cp -r tmp/lpdf-demo "$(PAGES_DIR)/www/assets/js/lpdf-demo" && \
	echo ">>> $(PAGES_DIR)/www/assets/js/lpdf-demo updated." && \
	mkdir -p "$(PAGES_DIR)/www/schema/1" && \
	cp schema/lpdf.xsd "$(PAGES_DIR)/www/schema/1/lpdf.xsd" && \
	cp schema/lpdf.xsd "$(PAGES_DIR)/www/schema/lpdf.xsd" && \
	echo ">>> $(PAGES_DIR)/www/schema updated (versioned at /1/, latest at the root)."
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Stamping the docs with this core, and checking their examples against it..."
	@echo ""
	@$(MAKE) --no-print-directory stamp-pages-docs
	@$(MAKE) --no-print-directory check-pages-docs

# Local-dev variant: a plain portal build bakes .env.local values in, so its
# bundles are copied over the committed ones.  Use this to test pages locally.
# Do NOT commit the output — run make build-pages before committing to restore
# sentinel values for CI deployment.
dev-pages: build-pages-engine sync-examples sync-invoice-map build-demo-viewer
	@test -d "$(PAGES_DIR)/www" || (echo "ERROR: pages checkout not found at $(PAGES_DIR)" && exit 1)
	cd "$(PORTAL_UI_DIR)" && npm run build
	cd "$(PAGES_DIR)/ui" && npm run build
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Copying pages assets (local dev)..."
	@echo ""
	cp "$(PORTAL_UI_DIR)"/dist/lpdf-pages*.js "$(PAGES_DIR)/www/assets/js/" && \
	echo ">>> $(PAGES_DIR)/www/assets/js/lpdf-pages*.js updated." && \
	cp "$(PORTAL_UI_DIR)/dist/lpdf-docs.js" "$(PAGES_DIR)/www/assets/js/lpdf-docs.js" && \
	echo ">>> $(PAGES_DIR)/www/assets/js/lpdf-docs.js updated." && \
	cp dist/pages-web/lpdf.js "$(PAGES_DIR)/ui/demo/lpdf-web.js" && \
	cp dist/pages-web/lpdf_bg.wasm "$(PAGES_DIR)/ui/demo/lpdf_bg.wasm" && \
	echo ">>> $(PAGES_DIR)/ui/demo WASM updated." && \
	rm -rf tmp/lpdf-demo && mkdir -p tmp/lpdf-demo && \
	cp -r "$(PAGES_DIR)/ui/demo/." tmp/lpdf-demo/ && \
	cp "$(PAGES_DIR)/ui/dist/lpdf-demo.js" tmp/lpdf-demo/lpdf-demo.js && \
	rm -rf "$(PAGES_DIR)/www/assets/js/lpdf-demo" && \
	cp -r tmp/lpdf-demo "$(PAGES_DIR)/www/assets/js/lpdf-demo" && \
	echo ">>> $(PAGES_DIR)/www/assets/js/lpdf-demo updated." && \
	mkdir -p "$(PAGES_DIR)/www/schema/1" && \
	cp schema/lpdf.xsd "$(PAGES_DIR)/www/schema/1/lpdf.xsd" && \
	cp schema/lpdf.xsd "$(PAGES_DIR)/www/schema/lpdf.xsd" && \
	echo ">>> $(PAGES_DIR)/www/schema updated (versioned at /1/, latest at the root)."
	@echo ""
	@echo "-------------------------------"
	@echo ">>> Stamping and building the docs site (local dev)..."
	@echo ""
	@$(MAKE) --no-print-directory stamp-pages-docs
	@$(MAKE) --no-print-directory build-pages-docs
