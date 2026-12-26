.PHONY: css dev build test pw pw-ui check docker push

PUSH_MESSAGE := $(strip $(or $(MESSAGE),$(msg),$(wordlist 2,$(words $(MAKECMDGOALS)),$(MAKECMDGOALS))))

ifneq (,$(filter push,$(MAKECMDGOALS)))
$(eval $(PUSH_MESSAGE):;@:)
endif

css:
	npm run build:assets

dev: css
	CASHCOMPASS_DEV=true cargo run

build: css
	cargo build --release

test: css
	cargo test
	cargo clippy --all-targets -- -D warnings
	cargo fmt --check

pw: build
	rm -f /tmp/cashcompass_test.db /tmp/cashcompass_test.db-shm /tmp/cashcompass_test.db-wal
	npx playwright test --reporter=list

pw-ui: build
	npx playwright test --ui

check: test pw

docker:
	docker build -t cashcompass:local .

push: check
	@if [ -z "$(PUSH_MESSAGE)" ]; then \
		echo 'Usage: make push MESSAGE="commit message"'; \
		echo '   or: make push commit message'; \
		exit 1; \
	fi
	git add -A
	git commit -m "feat: $(PUSH_MESSAGE)"
	git push
