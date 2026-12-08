import os

import matplotlib.pyplot as plt
plt.show = plt.close

# Since version 1.5, pypulseq doesn't include its examples in the PyPI packet.
# The 12 example files are downloaded manually.

from pp_1_5_examples import write_epi
from pp_1_5_examples import write_epi_label
from pp_1_5_examples import write_epi_se
from pp_1_5_examples import write_epi_se_rs
from pp_1_5_examples import write_gre
from pp_1_5_examples import write_gre_label
from pp_1_5_examples import write_gre_label_softdelay
from pp_1_5_examples import write_haste
from pp_1_5_examples import write_mprage
from pp_1_5_examples import write_radial_gre
from pp_1_5_examples import write_tse
from pp_1_5_examples import write_ute

# These scripts have no main and run on import - skipped here (same as in 1.4)
# import pp_1_5_examples.write_2Dt1_mprage
# import pp_1_5_examples.write_3Dt1_mprage
# os.replace("2d_mprage_pypulseq.seq", "pypulseq/1.5.0.post1/2d_t1_mprage.seq")
# os.replace("256_3d_t1_mprage_pypulseq.seq", "pypulseq/1.5.0.post1/3d_t1_mprage.seq")

# This uses the new soft delay extension but does not produce .seq files
# from pp_1_5_examples import soft_delay_simple_example
# soft_delay_simple_example.main()

write_epi.main(False, True, "pypulseq/1.5.0.post1/epi.seq")
write_epi_label.main(False, True, "pypulseq/1.5.0.post1/epi_label.seq")
write_epi_se.main(False, True, "pypulseq/1.5.0.post1/epi_se.seq")
write_epi_se_rs.main(False, True, "pypulseq/1.5.0.post1/epi_se_rs.seq")
write_gre.main(False, True, "pypulseq/1.5.0.post1/gre.seq")
write_gre_label.main(False, True, "pypulseq/1.5.0.post1/gre_label.seq")
write_gre_label_softdelay.main(False, True, "pypulseq/1.5.0.post1/gre_label_softdelay.seq")
write_haste.main(False, True, "pypulseq/1.5.0.post1/haste.seq")
write_mprage.main(False, True, "pypulseq/1.5.0.post1/mprage.seq")
write_radial_gre.main(False, True, "pypulseq/1.5.0.post1/gre_radial.seq")
write_tse.main(False, True, "pypulseq/1.5.0.post1/tse.seq")
write_ute.main(False, True, "pypulseq/1.5.0.post1/ute.seq")
