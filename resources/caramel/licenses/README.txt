Licences in the Caramel-2 runtime download
==========================================

LICENSE, NOTICE
    Caramel-2 (Apache-2.0, Cloudy Softwares Inc.), distilled from OpenBMB's VoxCPM2.

libsndfile-LGPL-2.1.txt
    libsndfile 1.2.2 (LGPL-2.1-or-later), a separate, replaceable library shipped by the
    SoundFile package: runtime/lib/python3.12/site-packages/_soundfile_data/libsndfile_arm64.dylib.
    Source: https://github.com/libsndfile/libsndfile/releases/tag/1.2.2
    Build scripts: https://github.com/bastibe/libsndfile-binaries

flac.txt, libogg.txt, libvorbis.txt, opus.txt
    The codec libraries built into that libsndfile (BSD licences, Xiph.Org and others).

python-LICENSE.txt and python-*.txt
    CPython 3.12 (PSF) and the libraries built into it by
    https://github.com/astral-sh/python-build-standalone.

Python packages
    Each package keeps its licence in runtime/lib/python3.12/site-packages/*.dist-info.
    Tokenizers 0.22.2 (Apache-2.0, https://github.com/huggingface/tokenizers) ships no licence
    file of its own; the Apache License 2.0 text is in LICENSE.
