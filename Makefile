
watch-build:
	ESP_IDF_SDKCONFIG_DEFAULTS=$(CURDIR)/SmartWatch/sdkconfig.defaults cargo build --release -p smart_watch
watch-run:
	ESP_IDF_SDKCONFIG_DEFAULTS=$(CURDIR)/SmartWatch/sdkconfig.defaults cargo run --release -p smart_watch

display-build:
	ESP_IDF_SDKCONFIG_DEFAULTS=$(CURDIR)/Display/sdkconfig.defaults cargo build --release -p display
display-run:
	ESP_IDF_SDKCONFIG_DEFAULTS=$(CURDIR)/Display/sdkconfig.defaults cargo run --release -p display

light-build:
	ESP_IDF_SDKCONFIG_DEFAULTS=$(CURDIR)/LightControll/sdkconfig.defaults cargo build --release -p light_controll
light-run:
	ESP_IDF_SDKCONFIG_DEFAULTS=$(CURDIR)/LightControll/sdkconfig.defaults cargo run --release -p light_controll
