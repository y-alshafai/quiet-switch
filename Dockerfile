FROM mcr.microsoft.com/dotnet/sdk:10.0 AS build
WORKDIR /src
COPY About.txt .
COPY src/ src/
COPY tests/ tests/
RUN dotnet run --project tests/Behavior -c Release
RUN for rid in win-x86 win-x64 win-arm64; do \
      dotnet publish src/QuietSwitch -c Release -r "$rid" --self-contained \
        -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true \
        -p:DebugType=None -warnaserror -o "/release/$rid" || exit 1; \
    done

FROM debian:trixie-slim AS installer-build
RUN apt-get update && apt-get install -y --no-install-recommends nsis \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /release/ /payload/
COPY --from=build /usr/share/dotnet/LICENSE.txt /notices/Microsoft-dotnet-LICENSE.txt
COPY --from=build /usr/share/dotnet/ThirdPartyNotices.txt /notices/Microsoft-dotnet-ThirdPartyNotices.txt
COPY src/QuietSwitch/QuietSwitch.csproj src/QuietSwitch/QuietSwitch.ico /src/src/QuietSwitch/
COPY README.md LICENSE About.txt installer/QuietSwitch.nsi installer/Setup-Wizard.bmp installer/Setup-Header.bmp /src/
RUN mkdir /output \
    && app_version="$(sed -n 's/.*<Version>\(.*\)<\/Version>.*/\1/p' /src/src/QuietSwitch/QuietSwitch.csproj)" \
    && release_label="$(sed -n 's/.*<InformationalVersion>\(.*\)<\/InformationalVersion>.*/\1/p' /src/src/QuietSwitch/QuietSwitch.csproj)" \
    && makensis -WX "-DAPP_VERSION=$app_version" "-DAPP_RELEASE_LABEL=$release_label" /src/QuietSwitch.nsi

FROM scratch AS installer
COPY --from=installer-build /output/ /

FROM scratch AS bundle
COPY --from=installer-build /output/ /setup/
COPY --from=build /release/ /portable/
COPY --from=installer-build /notices/ /notices/

FROM scratch AS release
COPY --from=build /release/ /
