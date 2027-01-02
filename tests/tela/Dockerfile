# O mesmo WebKit que o Workmode usa no Linux, em uma tela virtual
FROM ubuntu:26.04
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends python3-gi python3-gi-cairo gir1.2-webkit2-4.1 xvfb xauth dbus fonts-noto-core > /dev/null
